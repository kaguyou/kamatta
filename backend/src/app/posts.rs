//! 投稿機能のユースケース(sd03 タイムライン・sd04 投稿作成・sd05 投稿詳細・sd10 絞り込み・sd39 リアクション・sd41 投稿削除)。
//! domain の trait だけに依存し、SQL や HTTP の詳細は持たない(ARCHITECTURE.md §2)。
use std::sync::Arc;

use crate::domain::auto_login_token::{Principal, TokenGenerator};
use crate::domain::clock::Clock;
use crate::domain::department::{DepartmentId, DepartmentOptions, DepartmentRepo};
use crate::domain::error::{DomainError, DomainResult};
use crate::domain::media::{
    IssuedUploadUrl, MediaKind, MediaStorage, UploadFileSpec, is_profile_storage_path,
    validate_post_media_paths, validate_stored_object, validate_upload_request,
};
use crate::domain::post::{
    CreatePostInput, DeletePostOutcome, DirectMessageUnreadRepo, DraftItem, FollowQueryRepo,
    FollowingTimelineOutcome, LikeToggleOutcome, MAX_POLL_OPTIONS, NOTIFICATION_KIND_LIKE,
    NOTIFICATION_KIND_NEW_POST, NOTIFICATION_KIND_REPLY, NOTIFICATION_KIND_SHARE, NewPostMedia,
    PollVoteOutcome, PostCountOutcome, PostDetailOutcome, PostFilter, PostId, PostItem,
    PostMediaItem, PostNotificationRepo, PostRepo, PostVisibility, SaveDraftInput,
    ShareToggleOutcome, StoredPostItem, TimelineOutcome, TimelineTab, normalize_limit_offset,
    validate_draft_body, validate_draft_poll_options, validate_place, validate_published_body,
    validate_published_poll_options, validate_visibility,
};
use crate::domain::user::UserId;
use crate::domain::user_operation_log::{UserOperation, UserOperationLogRepo};

/// sd03・04・05・10・39・41 の依存(entry で組み立て、`AppState` から `FromRef` で渡す)。
#[derive(Clone)]
pub struct PostsDeps {
    /// 投稿DM。投稿作成(sd04)・削除(sd41)は操作ログの記録と 1 つのトランザクションで行う(ADR-0086 の形 1)
    pub posts: Arc<dyn PostRepo>,
    pub departments: Arc<dyn DepartmentRepo>,
    pub follows: Arc<dyn FollowQueryRepo>,
    pub direct_messages: Arc<dyn DirectMessageUnreadRepo>,
    pub notifications: Arc<dyn PostNotificationRepo>,
    pub media_storage: Arc<dyn MediaStorage>,
    pub token_generator: Arc<dyn TokenGenerator>,
    pub user_operation_logs: Arc<dyn UserOperationLogRepo>,
    pub clock: Arc<dyn Clock>,
}

/// sd04-24 の投稿作成コマンド。
#[derive(Debug, Clone)]
pub struct CreatePostCommand {
    pub draft_id: Option<PostId>,
    pub body: String,
    pub visibility: PostVisibility,
    pub department_ids: Vec<DepartmentId>,
    pub place: Option<String>,
    pub media: Option<NewPostMedia>,
    pub poll_options: Vec<String>,
}

/// sd04-56 の下書き保存コマンド。
#[derive(Debug, Clone)]
pub struct SaveDraftCommand {
    pub draft_id: Option<PostId>,
    pub body: String,
    pub visibility: PostVisibility,
    pub department_ids: Vec<DepartmentId>,
    pub place: Option<String>,
    pub poll_options: Vec<String>,
}

/// sd04・sd10: 公開先・絞り込みに選べるカレッジ・学科・学年の一覧を取得する。
pub async fn list_department_options(deps: &PostsDeps) -> DomainResult<DepartmentOptions> {
    let departments = deps.departments.list_all().await?;
    Ok(DepartmentOptions { departments, grades: vec![1, 2, 3, 4] })
}

/// sd03-2〜9: 全体タイムライン(絞り込み条件・公開範囲内)と未読 DM の有無を取得する。
pub async fn list_timeline(
    deps: &PostsDeps,
    viewer_id: UserId,
    filter: PostFilter,
    limit: Option<i64>,
    offset: Option<i64>,
) -> DomainResult<TimelineOutcome> {
    let (limit, offset) = normalize_limit_offset(limit, offset)?;
    let viewer = deps.posts.find_viewer(viewer_id).await?.ok_or(DomainError::Unauthorized)?;
    // sd03-3〜5: 公開範囲内の投稿を取得する
    let stored = deps.posts.list_timeline(&viewer, &filter, limit, offset).await?;
    let posts = sign_post_list(deps, viewer_id, stored).await;
    // sd03-6〜8: 未読のダイレクトメッセージがあるかを取得する
    let has_unread_dm = deps.direct_messages.has_unread(viewer_id).await?;
    Ok(TimelineOutcome { posts, has_unread_dm })
}

/// sd03-13〜20: フォロー中の投稿(公開範囲内。フォロー中の共有も含む)を取得する。
pub async fn list_following_timeline(
    deps: &PostsDeps,
    viewer_id: UserId,
    filter: PostFilter,
    limit: Option<i64>,
    offset: Option<i64>,
) -> DomainResult<FollowingTimelineOutcome> {
    let (limit, offset) = normalize_limit_offset(limit, offset)?;
    let viewer = deps.posts.find_viewer(viewer_id).await?.ok_or(DomainError::Unauthorized)?;
    // sd03-14〜16: フォロー中のユーザーを取得する
    let followee_ids = deps.follows.list_followee_ids(viewer_id).await?;
    if followee_ids.is_empty() {
        return Ok(FollowingTimelineOutcome { posts: Vec::new() });
    }
    // sd03-17〜19: 公開範囲内のフォロー中ユーザーの投稿を取得する
    let stored =
        deps.posts.list_following_timeline(&viewer, &followee_ids, &filter, limit, offset).await?;
    let posts = sign_post_list(deps, viewer_id, stored).await;
    Ok(FollowingTimelineOutcome { posts })
}

/// sd10-8〜11: タイムライン絞り込み条件に該当する公開範囲内の投稿件数を数える。
pub async fn count_posts(
    deps: &PostsDeps,
    viewer_id: UserId,
    tab: TimelineTab,
    filter: PostFilter,
) -> DomainResult<PostCountOutcome> {
    let viewer = deps.posts.find_viewer(viewer_id).await?.ok_or(DomainError::Unauthorized)?;
    let count = match tab {
        TimelineTab::All => deps.posts.count_timeline(&viewer, None, &filter).await?,
        TimelineTab::Following => {
            let followee_ids = deps.follows.list_followee_ids(viewer_id).await?;
            if followee_ids.is_empty() {
                0
            } else {
                deps.posts.count_timeline(&viewer, Some(&followee_ids), &filter).await?
            }
        }
    };
    Ok(PostCountOutcome { count })
}

/// sd04-8〜14: 自分の下書き一覧(公開先・アンケート選択肢つき)を取得する。
pub async fn list_drafts(deps: &PostsDeps, user_id: UserId) -> DomainResult<Vec<DraftItem>> {
    deps.posts.list_drafts(user_id).await
}

/// sd04-56〜62: 下書きを保存する(公開範囲・選んだ学科・アンケート選択肢も一緒に保存する)。
pub async fn save_draft(
    deps: &PostsDeps,
    user_id: UserId,
    cmd: SaveDraftCommand,
) -> DomainResult<DraftItem> {
    let body = validate_draft_body(&cmd.body)?;
    let place = validate_place(cmd.place.as_deref())?;
    let poll_options = validate_draft_poll_options(&cmd.poll_options)?;
    if body.is_empty() && place.is_none() && poll_options.is_empty() {
        return Err(DomainError::Invalid("下書きに保存する内容が空です".into()));
    }
    let department_ids = validate_visibility(cmd.visibility, &cmd.department_ids, false)?;
    ensure_departments_exist(deps, &department_ids).await?;

    let input = SaveDraftInput {
        draft_id: cmd.draft_id,
        body,
        visibility: cmd.visibility,
        department_ids,
        place,
        poll_options,
    };
    let now = deps.clock.now();
    deps.posts.save_draft(user_id, &input, now).await?.ok_or(DomainError::NotFound)
}

/// sd04-20〜22: 写真・動画の一時アップロード URL 一覧を発行する(ADR-0016・ADR-0069)。
pub async fn issue_upload_urls(
    deps: &PostsDeps,
    user_id: UserId,
    file_kind: MediaKind,
    files: &[UploadFileSpec],
) -> DomainResult<Vec<IssuedUploadUrl>> {
    // sd04-21: 種類・件数・容量を確認する
    let extensions = validate_upload_request(file_kind, files)?;
    let max_bytes = file_kind.max_bytes();
    let mut issued = Vec::with_capacity(files.len());
    for (file, ext) in files.iter().zip(extensions) {
        let rand = deps.token_generator.generate()?;
        let key_token: String = rand.as_str().chars().take(32).collect();
        let storage_path = format!("posts/{}/{}.{}", user_id.0, key_token, ext);
        // sd04-22: ストレージから一時アップロード URL を発行する
        let url = deps
            .media_storage
            .issue_upload_url(&storage_path, file.content_type.trim(), max_bytes)
            .await?;
        issued.push(url);
    }
    Ok(issued)
}

/// sd04-24〜49: 投稿を公開する(新規投稿または下書きの公開、写真動画・アンケート・公開先・ベル通知・操作ログ)。
pub async fn create_post(
    deps: &PostsDeps,
    user_id: UserId,
    cmd: CreatePostCommand,
) -> DomainResult<PostItem> {
    let viewer = deps.posts.find_viewer(user_id).await?.ok_or(DomainError::Unauthorized)?;
    // sd04-19・52: 本文・場所・アンケート・公開範囲・添付ファイルを検証する
    let body = validate_published_body(&cmd.body)?;
    let place = validate_place(cmd.place.as_deref())?;
    let poll_options = validate_published_poll_options(&cmd.poll_options)?;
    let department_ids = validate_visibility(cmd.visibility, &cmd.department_ids, true)?;
    ensure_departments_exist(deps, &department_ids).await?;

    let media = match cmd.media {
        Some(m) => {
            let paths = validate_post_media_paths(user_id, m.file_kind, &m.storage_paths)?;
            // sd04-24: 実際にアップロードされたか・ADR-0069 の容量と形式を守っているかを確かめる
            // (署名付きアップロード URL では容量と形式を縛れないため、ここで止める)
            for path in &paths {
                let info = deps.media_storage.stat(path).await?.ok_or_else(|| {
                    DomainError::Invalid(format!("添付ファイルがアップロードされていない: {path}"))
                })?;
                validate_stored_object(m.file_kind, path, &info)?;
            }
            Some(NewPostMedia { file_kind: m.file_kind, storage_paths: paths })
        }
        None => None,
    };

    let input = CreatePostInput {
        draft_id: cmd.draft_id,
        body: body.clone(),
        visibility: cmd.visibility,
        department_ids: department_ids.clone(),
        place,
        media,
        poll_options,
    };
    let now = deps.clock.now();

    // sd04-25〜40・47〜49: 下書きの公開 または 新規投稿の登録と、投稿作成の操作ログ(種別 9)を 1 Tx で行う(ADR-0086 の形 1)
    let post_id = match cmd.draft_id {
        Some(draft_id) => deps
            .posts
            .publish_draft_post(user_id, draft_id, &input, now)
            .await?
            .ok_or(DomainError::NotFound)?,
        None => deps.posts.publish_new_post(user_id, &input, now).await?,
    };

    // sd04-41〜46: 通知ベルをオンにしている公開範囲内のユーザーに新しい投稿を通知する(種別 5)
    let recipients = deps
        .notifications
        .list_bell_subscribers_in_scope(user_id, cmd.visibility, &department_ids)
        .await?;
    if !recipients.is_empty() {
        let detail = notification_preview("新しい投稿: ", &body);
        deps.notifications
            .notify_users_if_enabled(
                &recipients,
                user_id,
                post_id,
                NOTIFICATION_KIND_NEW_POST,
                &detail,
                now,
            )
            .await?;
    }

    let stored = deps
        .posts
        .find_visible_post(post_id, &viewer)
        .await?
        .ok_or_else(|| DomainError::Internal("作成した投稿の取得に失敗".into()))?;
    sign_post(deps, user_id, stored).await
}

/// sd05-2〜10: 投稿詳細とコメント一覧を取得する(公開範囲外・削除済み・下書きは 404)。
pub async fn get_post_detail(
    deps: &PostsDeps,
    viewer_id: UserId,
    post_id: PostId,
) -> DomainResult<PostDetailOutcome> {
    let viewer = deps.posts.find_viewer(viewer_id).await?.ok_or(DomainError::Unauthorized)?;
    // sd05-3〜5: 公開範囲内の投稿を取得する
    let stored_post =
        deps.posts.find_visible_post(post_id, &viewer).await?.ok_or(DomainError::NotFound)?;
    // sd05-6〜8: 公開範囲内のコメント一覧を取得する
    let stored_comments = deps.posts.list_visible_comments(post_id, &viewer).await?;
    let mut combined = Vec::with_capacity(1 + stored_comments.len());
    combined.push(stored_post);
    combined.extend(stored_comments);
    let mut signed = sign_post_list(deps, viewer_id, combined).await;
    let post = signed.remove(0);
    Ok(PostDetailOutcome { post, comments: signed })
}

/// sd05-12〜22: 投稿にコメントを登録する(親投稿の公開範囲・公開先を引き継ぐ)。
pub async fn create_comment(
    deps: &PostsDeps,
    user_id: UserId,
    parent_post_id: PostId,
    body: &str,
) -> DomainResult<PostItem> {
    let body = validate_published_body(body)?;
    let viewer = deps.posts.find_viewer(user_id).await?.ok_or(DomainError::Unauthorized)?;
    // 親投稿が公開範囲内にあることを確認(範囲外は 404)
    let parent = deps
        .posts
        .find_visible_post_meta(parent_post_id, &viewer)
        .await?
        .ok_or(DomainError::NotFound)?;
    // コメントへのコメントは受け付けない(アプリに返信の返信は無く、sd41 の論理削除も 1 段しか辿らない)
    if parent.reply_to_id.is_some() {
        return Err(DomainError::Invalid("コメントには返信できない".into()));
    }

    let now = deps.clock.now();
    // sd05-13〜15: 親の公開範囲と公開先を引き継いでコメントを登録する
    let comment_id = deps.posts.create_comment(user_id, &parent, &body, now).await?;

    // sd05-16〜18: 親投稿の投稿者に返信を通知する(種別 3、自分への返信は除く)
    if parent.author_id != user_id {
        let detail = notification_preview("コメント: ", &body);
        deps.notifications
            .notify_users_if_enabled(
                &[parent.author_id],
                user_id,
                comment_id,
                NOTIFICATION_KIND_REPLY,
                &detail,
                now,
            )
            .await?;
    }

    // sd05-19〜21: コメントの作成を記録する
    let log_detail = format!("post_id={},reply_to_id={}", comment_id.0, parent_post_id.0);
    deps.user_operation_logs
        .record(user_id, UserOperation::CreateComment, Some(&log_detail), now)
        .await?;

    let stored = deps
        .posts
        .find_visible_post(comment_id, &viewer)
        .await?
        .ok_or_else(|| DomainError::Internal("作成したコメントの取得に失敗".into()))?;
    sign_post(deps, user_id, stored).await
}

/// sd39-2〜17: いいねを切り替える(範囲外は 404、ADR-0009・ADR-0011)。
pub async fn toggle_like(
    deps: &PostsDeps,
    user_id: UserId,
    post_id: PostId,
) -> DomainResult<LikeToggleOutcome> {
    let viewer = deps.posts.find_viewer(user_id).await?.ok_or(DomainError::Unauthorized)?;
    let meta =
        deps.posts.find_visible_post_meta(post_id, &viewer).await?.ok_or(DomainError::NotFound)?;
    let now = deps.clock.now();

    // sd39-3〜13: いいね登録/物理削除 + いいね数 ± 1
    let outcome = deps.posts.toggle_like(user_id, post_id, now).await?;

    // sd39-6〜8: いいね登録時のみ投稿者に通知する(種別 1、自分自身は除く)
    if outcome.liked && meta.author_id != user_id {
        deps.notifications
            .notify_users_if_enabled(
                &[meta.author_id],
                user_id,
                post_id,
                NOTIFICATION_KIND_LIKE,
                "あなたの投稿にいいねしました",
                now,
            )
            .await?;
    }

    // sd39-14〜16: いいねを記録する
    let detail = format!("{}:post_id={}", if outcome.liked { "like" } else { "unlike" }, post_id.0);
    deps.user_operation_logs
        .record(user_id, UserOperation::TogglePostLike, Some(&detail), now)
        .await?;
    Ok(outcome)
}

/// sd39-19〜34: 共有を切り替える(範囲外は 404、ADR-0009・ADR-0011)。
pub async fn toggle_share(
    deps: &PostsDeps,
    user_id: UserId,
    post_id: PostId,
) -> DomainResult<ShareToggleOutcome> {
    let viewer = deps.posts.find_viewer(user_id).await?.ok_or(DomainError::Unauthorized)?;
    let meta =
        deps.posts.find_visible_post_meta(post_id, &viewer).await?.ok_or(DomainError::NotFound)?;
    let now = deps.clock.now();

    // sd39-20〜30: 共有登録/物理削除 + 共有数 ± 1
    let outcome = deps.posts.toggle_share(user_id, post_id, now).await?;

    // sd39-23〜25: 共有登録時のみ投稿者に通知する(種別 2、自分自身は除く)
    if outcome.shared && meta.author_id != user_id {
        deps.notifications
            .notify_users_if_enabled(
                &[meta.author_id],
                user_id,
                post_id,
                NOTIFICATION_KIND_SHARE,
                "あなたの投稿を共有しました",
                now,
            )
            .await?;
    }

    // sd39-31〜33: 共有・取り消しを記録する
    let detail =
        format!("{}:post_id={}", if outcome.shared { "share" } else { "unshare" }, post_id.0);
    deps.user_operation_logs
        .record(user_id, UserOperation::TogglePostShare, Some(&detail), now)
        .await?;
    Ok(outcome)
}

/// sd39-36〜46: アンケートに投票する(1 人 1 票、範囲外は 404)。
pub async fn vote_poll(
    deps: &PostsDeps,
    user_id: UserId,
    post_id: PostId,
    sort_order: i32,
) -> DomainResult<PollVoteOutcome> {
    if !(1..=MAX_POLL_OPTIONS as i32).contains(&sort_order) {
        return Err(DomainError::Invalid("選択肢の番号が不正です".into()));
    }
    let viewer = deps.posts.find_viewer(user_id).await?.ok_or(DomainError::Unauthorized)?;
    deps.posts.find_visible_post_meta(post_id, &viewer).await?.ok_or(DomainError::NotFound)?;

    if !deps.posts.has_poll_option(post_id, sort_order).await? {
        return Err(DomainError::Invalid("指定したアンケート選択肢が見つかりません".into()));
    }

    let now = deps.clock.now();
    // sd39-37〜39 & 43〜45: 投票登録(重複時は登録せず集計のみ返す)
    let (inserted_now, poll) = deps.posts.vote_poll(user_id, post_id, sort_order, now).await?;

    // sd39-40〜42: 登録できた場合のみ操作ログを記録する
    if inserted_now {
        let detail = format!("post_id={},sort_order={}", post_id.0, sort_order);
        deps.user_operation_logs
            .record(user_id, UserOperation::VotePoll, Some(&detail), now)
            .await?;
    }

    Ok(PollVoteOutcome { post_id, already_voted: !inserted_now, poll })
}

/// sd41-4〜25: 投稿を論理削除する(本人または管理者。sd26・sd28 からも再利用する)。
pub async fn delete_post(
    deps: &PostsDeps,
    caller: Principal,
    post_id: PostId,
) -> DomainResult<DeletePostOutcome> {
    // sd41-5〜7: 削除できるか確認する
    let target = deps.posts.find_post_for_delete(post_id).await?.ok_or(DomainError::NotFound)?;

    match caller {
        Principal::User(uid) => {
            if target.author_id != uid {
                // 下書きや公開範囲外の投稿は存在を漏らさず 404 にする(product-specs/アカウントと設定.md)
                if target.is_draft {
                    return Err(DomainError::NotFound);
                }
                let viewer = deps.posts.find_viewer(uid).await?.ok_or(DomainError::Unauthorized)?;
                if !viewer.can_view(
                    target.author_id,
                    target.visibility,
                    &target.visibility_department_ids,
                    target.parent_author_id,
                ) {
                    return Err(DomainError::NotFound);
                }
                return Err(DomainError::Forbidden);
            }
        }
        Principal::Admin(_) => {
            // 管理者は任意の公開投稿・コメントを削除できる(sd26・sd28)
        }
    }

    let now = deps.clock.now();
    // sd41-8〜25: コメント・いいね・共有・投稿の論理削除と操作ログ(利用者=種別 14 / 管理者=種別 10)を 1 Tx で行う(ADR-0086 の形 1)
    let deleted = deps.posts.soft_delete_post(post_id, caller, now).await?;
    if !deleted {
        return Err(DomainError::NotFound);
    }

    Ok(DeletePostOutcome { post_id, status: "deleted" })
}

async fn ensure_departments_exist(deps: &PostsDeps, ids: &[DepartmentId]) -> DomainResult<()> {
    if ids.is_empty() {
        return Ok(());
    }
    let existing = deps.departments.existing_ids(ids).await?;
    if existing.len() != ids.len() {
        return Err(DomainError::Invalid("存在しない学科が含まれています".into()));
    }
    Ok(())
}

async fn sign_post(
    deps: &PostsDeps,
    viewer_id: UserId,
    stored: StoredPostItem,
) -> DomainResult<PostItem> {
    sign_post_list(deps, viewer_id, vec![stored])
        .await
        .pop()
        .ok_or_else(|| DomainError::Internal("署名した投稿が空".into()))
}

/// 投稿の一覧に添付と投稿者アイコン(`profiles/...`)の署名付き閲覧 URL を付ける。
/// 1 ページ分をまとめて 1 回で署名し、1 件または全体の署名に失敗しても一覧全体を 500 にせず、
/// 失敗した添付は外しアイコンは `None` で返す(`social.rs`・`events.rs` と同じ方針)。
async fn sign_post_list(
    deps: &PostsDeps,
    viewer_id: UserId,
    stored_list: Vec<StoredPostItem>,
) -> Vec<PostItem> {
    let mut paths = Vec::new();
    for s in &stored_list {
        for m in &s.media {
            paths.push(m.storage_path.clone());
        }
        if let Some(icon) = s.author.icon_url.as_deref()
            && is_profile_storage_path(icon)
        {
            paths.push(icon.to_string());
        }
    }
    let urls = if paths.is_empty() {
        Vec::new()
    } else {
        match deps.media_storage.issue_download_urls(&paths).await {
            Ok(urls) if urls.len() == paths.len() => urls,
            _ => vec![None; paths.len()],
        }
    };
    let mut urls = urls.into_iter();
    let mut out = Vec::with_capacity(stored_list.len());
    for mut stored in stored_list {
        let mut media = Vec::with_capacity(stored.media.len());
        for item in &stored.media {
            if let Some(url) = urls.next().flatten() {
                media.push(PostMediaItem {
                    sort_order: item.sort_order,
                    file_kind: item.file_kind,
                    url,
                });
            }
        }
        if stored.author.icon_url.as_deref().is_some_and(is_profile_storage_path) {
            stored.author.icon_url = urls.next().flatten();
        } else {
            stored.author.icon_url = None;
        }
        out.push(stored.into_post_item(viewer_id, media));
    }
    out
}

fn notification_preview(prefix: &str, body: &str) -> String {
    let mut out = String::from(prefix);
    let max_body = 500usize.saturating_sub(prefix.chars().count());
    out.extend(body.chars().take(max_body));
    out
}

#[cfg(test)]
mod tests {
    use std::collections::{HashMap, HashSet};
    use std::sync::Mutex;

    use async_trait::async_trait;
    use chrono::{DateTime, TimeZone, Utc};

    use super::*;
    use crate::domain::admin_operation_log::AdminOperation;
    use crate::domain::auto_login_token::{AdminId, RawToken};
    use crate::domain::department::Department;
    use crate::domain::media::{MAX_PHOTO_BYTES, StoredObjectInfo, UPLOAD_URL_TTL_SECS};
    use crate::domain::post::{
        PollOptionItem, PostAuthor, PostDeleteTarget, PostPoll, PostViewer, StoredPostMedia,
        VisiblePostMeta, post_log_detail,
    };
    use crate::domain::user::UserType;
    use crate::domain::user_operation_log::UserOperationLogEntry;

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 17, 12, 0, 0).single().expect("valid time")
    }

    struct FixedClock(DateTime<Utc>);
    impl Clock for FixedClock {
        fn now(&self) -> DateTime<Utc> {
            self.0
        }
    }

    struct SeqTokenGen(Mutex<u64>);
    impl TokenGenerator for SeqTokenGen {
        fn generate(&self) -> DomainResult<RawToken> {
            let mut n = self.0.lock().expect("lock");
            *n += 1;
            RawToken::new(format!("{:064x}", *n))
        }
    }

    struct FakeDepartmentRepo(Vec<Department>);
    #[async_trait]
    impl DepartmentRepo for FakeDepartmentRepo {
        async fn find_by_student_number(
            &self,
            _student_number: &str,
        ) -> DomainResult<Option<DepartmentId>> {
            Ok(None)
        }
        async fn list_all(&self) -> DomainResult<Vec<Department>> {
            Ok(self.0.clone())
        }
        async fn existing_ids(&self, ids: &[DepartmentId]) -> DomainResult<Vec<DepartmentId>> {
            let valid: HashSet<DepartmentId> = self.0.iter().map(|d| d.department_id).collect();
            Ok(ids.iter().copied().filter(|id| valid.contains(id)).collect())
        }
    }

    struct FakeFollowRepo(HashMap<UserId, Vec<UserId>>);
    #[async_trait]
    impl FollowQueryRepo for FakeFollowRepo {
        async fn list_followee_ids(&self, follower_id: UserId) -> DomainResult<Vec<UserId>> {
            Ok(self.0.get(&follower_id).cloned().unwrap_or_default())
        }
    }

    struct FakeDmRepo(HashSet<UserId>);
    #[async_trait]
    impl DirectMessageUnreadRepo for FakeDmRepo {
        async fn has_unread(&self, user_id: UserId) -> DomainResult<bool> {
            Ok(self.0.contains(&user_id))
        }
    }

    #[derive(Debug, Clone)]
    struct RecordedNotif {
        recipients: Vec<UserId>,
        actor: UserId,
        post_id: PostId,
        kind: i32,
    }

    struct FakeNotifRepo {
        bell_subscribers: Vec<UserId>,
        sent: Mutex<Vec<RecordedNotif>>,
    }
    #[async_trait]
    impl PostNotificationRepo for FakeNotifRepo {
        async fn list_bell_subscribers_in_scope(
            &self,
            _author_id: UserId,
            _visibility: PostVisibility,
            _target_department_ids: &[DepartmentId],
        ) -> DomainResult<Vec<UserId>> {
            Ok(self.bell_subscribers.clone())
        }
        async fn notify_users_if_enabled(
            &self,
            recipient_ids: &[UserId],
            actor_user_id: UserId,
            post_id: PostId,
            kind: i32,
            _detail: &str,
            _created_at: DateTime<Utc>,
        ) -> DomainResult<u64> {
            self.sent.lock().expect("lock").push(RecordedNotif {
                recipients: recipient_ids.to_vec(),
                actor: actor_user_id,
                post_id,
                kind,
            });
            Ok(recipient_ids.len() as u64)
        }
    }

    /// 偽のストレージ。既定では何でも「置いてある・署名できる」。`unsignable` は署名だけ失敗させ
    /// (Supabase の一括署名がそのパスだけ `error` を返す場合)、`objects` に書いたパスは stat の結果を差し替える。
    #[derive(Default)]
    struct FakeMediaStorage {
        unsignable: HashSet<String>,
        objects: HashMap<String, Option<StoredObjectInfo>>,
        download_calls: Mutex<usize>,
        fail_download: bool,
    }
    #[async_trait]
    impl MediaStorage for FakeMediaStorage {
        async fn issue_upload_url(
            &self,
            storage_path: &str,
            content_type: &str,
            _max_bytes: u64,
        ) -> DomainResult<IssuedUploadUrl> {
            Ok(IssuedUploadUrl {
                upload_url: format!("https://storage.test/upload/{storage_path}"),
                storage_path: storage_path.to_string(),
                method: "PUT".into(),
                content_type: content_type.to_string(),
                expires_in_secs: UPLOAD_URL_TTL_SECS,
            })
        }
        async fn issue_download_urls(
            &self,
            storage_paths: &[String],
        ) -> DomainResult<Vec<Option<String>>> {
            *self.download_calls.lock().expect("lock") += 1;
            if self.fail_download {
                return Err(DomainError::Internal("storage unavailable".into()));
            }
            Ok(storage_paths
                .iter()
                .map(|p| {
                    (!self.unsignable.contains(p))
                        .then(|| format!("https://storage.test/signed/{p}"))
                })
                .collect())
        }
        async fn stat(&self, storage_path: &str) -> DomainResult<Option<StoredObjectInfo>> {
            Ok(self.objects.get(storage_path).cloned().unwrap_or_else(|| {
                Some(StoredObjectInfo { size_bytes: 1024, content_type: Some("image/jpeg".into()) })
            }))
        }
    }

    struct FakeUserLogs(Mutex<Vec<(UserId, UserOperation, Option<String>)>>);
    #[async_trait]
    impl UserOperationLogRepo for FakeUserLogs {
        async fn record(
            &self,
            user_id: UserId,
            operation: UserOperation,
            detail: Option<&str>,
            _logged_at: DateTime<Utc>,
        ) -> DomainResult<()> {
            self.0.lock().expect("lock").push((user_id, operation, detail.map(String::from)));
            Ok(())
        }
        async fn list_recent(
            &self,
            _limit: i64,
            _offset: i64,
        ) -> DomainResult<Vec<UserOperationLogEntry>> {
            Ok(Vec::new())
        }
    }

    struct FakeAdminLogs(Mutex<Vec<(AdminId, AdminOperation, i64)>>);

    #[derive(Clone)]
    struct MemPost {
        post_id: PostId,
        author_id: UserId,
        reply_to_id: Option<PostId>,
        body: String,
        place: Option<String>,
        visibility: PostVisibility,
        dept_ids: Vec<DepartmentId>,
        is_draft: bool,
        is_deleted: bool,
        posted_at: DateTime<Utc>,
        updated_at: Option<DateTime<Utc>>,
        like_count: i32,
        share_count: i32,
        media: Vec<StoredPostMedia>,
        poll_options: Vec<String>,
    }

    struct FakePostRepo {
        viewers: HashMap<UserId, PostViewer>,
        author_icons: Mutex<HashMap<UserId, String>>,
        posts: Mutex<Vec<MemPost>>,
        likes: Mutex<HashSet<(UserId, PostId)>>,
        shares: Mutex<HashSet<(UserId, PostId)>>,
        votes: Mutex<HashMap<(UserId, PostId), i32>>,
        next_id: Mutex<i64>,
        ulogs: Arc<FakeUserLogs>,
        alogs: Arc<FakeAdminLogs>,
    }

    impl FakePostRepo {
        fn new(
            viewers: Vec<PostViewer>,
            ulogs: Arc<FakeUserLogs>,
            alogs: Arc<FakeAdminLogs>,
        ) -> Self {
            Self {
                viewers: viewers.into_iter().map(|v| (v.user_id, v)).collect(),
                author_icons: Mutex::new(HashMap::new()),
                posts: Mutex::new(Vec::new()),
                likes: Mutex::new(HashSet::new()),
                shares: Mutex::new(HashSet::new()),
                votes: Mutex::new(HashMap::new()),
                next_id: Mutex::new(1),
                ulogs,
                alogs,
            }
        }

        fn to_stored(&self, p: &MemPost, viewer: &PostViewer, all: &[MemPost]) -> StoredPostItem {
            let likes = self.likes.lock().expect("lock");
            let shares = self.shares.lock().expect("lock");
            let votes = self.votes.lock().expect("lock");
            let comment_count = all
                .iter()
                .filter(|c| c.reply_to_id == Some(p.post_id) && !c.is_deleted && !c.is_draft)
                .count() as i64;
            let poll = if p.poll_options.is_empty() {
                None
            } else {
                let mut total = 0i64;
                let options: Vec<PollOptionItem> = p
                    .poll_options
                    .iter()
                    .enumerate()
                    .map(|(idx, text)| {
                        let so = (idx + 1) as i32;
                        let count = votes
                            .iter()
                            .filter(|((_, pid), v)| *pid == p.post_id && **v == so)
                            .count() as i64;
                        total += count;
                        PollOptionItem {
                            sort_order: so,
                            option_text: text.clone(),
                            vote_count: count,
                        }
                    })
                    .collect();
                let my_vote = votes.get(&(viewer.user_id, p.post_id)).copied();
                Some(PostPoll { options, total_votes: total, my_vote })
            };
            let author_v = self.viewers.get(&p.author_id);
            StoredPostItem {
                post_id: p.post_id,
                reply_to_id: p.reply_to_id,
                author: PostAuthor {
                    user_id: p.author_id,
                    display_name: format!("User {}", p.author_id.0),
                    user_type: author_v.map(|v| v.user_type).unwrap_or(UserType::Student),
                    college: None,
                    department_name: None,
                    grade: None,
                    icon_url: self.author_icons.lock().expect("lock").get(&p.author_id).cloned(),
                },
                body: p.body.clone(),
                place: p.place.clone(),
                visibility: p.visibility,
                visibility_department_ids: p.dept_ids.clone(),
                posted_at: p.posted_at,
                updated_at: p.updated_at,
                is_pinned: false,
                like_count: p.like_count,
                share_count: p.share_count,
                comment_count,
                liked_by_me: likes.contains(&(viewer.user_id, p.post_id)),
                shared_by_me: shares.contains(&(viewer.user_id, p.post_id)),
                shared_by_display_name: None,
                media: p.media.clone(),
                poll,
            }
        }

        fn parent_author_id(all: &[MemPost], p: &MemPost) -> Option<UserId> {
            p.reply_to_id.and_then(|pid| {
                all.iter().find(|x| x.post_id == pid && !x.is_deleted).map(|x| x.author_id)
            })
        }
    }

    #[async_trait]
    impl PostRepo for FakePostRepo {
        async fn find_viewer(&self, user_id: UserId) -> DomainResult<Option<PostViewer>> {
            Ok(self.viewers.get(&user_id).cloned())
        }
        async fn list_timeline(
            &self,
            viewer: &PostViewer,
            _filter: &PostFilter,
            limit: i64,
            offset: i64,
        ) -> DomainResult<Vec<StoredPostItem>> {
            let posts = self.posts.lock().expect("lock");
            let items: Vec<StoredPostItem> = posts
                .iter()
                .rev()
                .filter(|p| {
                    !p.is_deleted
                        && !p.is_draft
                        && p.reply_to_id.is_none()
                        && viewer.can_view(p.author_id, p.visibility, &p.dept_ids, None)
                })
                .skip(offset as usize)
                .take(limit as usize)
                .map(|p| self.to_stored(p, viewer, &posts))
                .collect();
            Ok(items)
        }
        async fn list_following_timeline(
            &self,
            viewer: &PostViewer,
            followee_ids: &[UserId],
            _filter: &PostFilter,
            limit: i64,
            offset: i64,
        ) -> DomainResult<Vec<StoredPostItem>> {
            let posts = self.posts.lock().expect("lock");
            let shares = self.shares.lock().expect("lock").clone();
            let items: Vec<StoredPostItem> = posts
                .iter()
                .rev()
                .filter(|p| {
                    let from_followee = followee_ids.contains(&p.author_id)
                        || followee_ids.iter().any(|f| shares.contains(&(*f, p.post_id)));
                    from_followee
                        && !p.is_deleted
                        && !p.is_draft
                        && p.reply_to_id.is_none()
                        && viewer.can_view(p.author_id, p.visibility, &p.dept_ids, None)
                })
                .skip(offset as usize)
                .take(limit as usize)
                .map(|p| self.to_stored(p, viewer, &posts))
                .collect();
            Ok(items)
        }
        async fn count_timeline(
            &self,
            viewer: &PostViewer,
            followee_ids: Option<&[UserId]>,
            _filter: &PostFilter,
        ) -> DomainResult<i64> {
            let posts = self.posts.lock().expect("lock");
            let c = posts
                .iter()
                .filter(|p| {
                    let follow_ok = followee_ids.is_none_or(|fs| fs.contains(&p.author_id));
                    follow_ok
                        && !p.is_deleted
                        && !p.is_draft
                        && p.reply_to_id.is_none()
                        && viewer.can_view(p.author_id, p.visibility, &p.dept_ids, None)
                })
                .count() as i64;
            Ok(c)
        }
        async fn list_drafts(&self, author_id: UserId) -> DomainResult<Vec<DraftItem>> {
            let posts = self.posts.lock().expect("lock");
            Ok(posts
                .iter()
                .filter(|p| p.author_id == author_id && p.is_draft && !p.is_deleted)
                .map(|p| DraftItem {
                    post_id: p.post_id,
                    body: p.body.clone(),
                    place: p.place.clone(),
                    visibility: p.visibility,
                    visibility_department_ids: p.dept_ids.clone(),
                    poll_options: p.poll_options.clone(),
                    saved_at: p.posted_at,
                })
                .collect())
        }
        async fn save_draft(
            &self,
            author_id: UserId,
            input: &SaveDraftInput,
            now: DateTime<Utc>,
        ) -> DomainResult<Option<DraftItem>> {
            let mut posts = self.posts.lock().expect("lock");
            if let Some(did) = input.draft_id {
                let Some(p) = posts.iter_mut().find(|p| {
                    p.post_id == did && p.author_id == author_id && p.is_draft && !p.is_deleted
                }) else {
                    return Ok(None);
                };
                p.body = input.body.clone();
                p.place = input.place.clone();
                p.visibility = input.visibility;
                p.dept_ids = input.department_ids.clone();
                p.poll_options = input.poll_options.clone();
                p.posted_at = now;
                return Ok(Some(DraftItem {
                    post_id: p.post_id,
                    body: p.body.clone(),
                    place: p.place.clone(),
                    visibility: p.visibility,
                    visibility_department_ids: p.dept_ids.clone(),
                    poll_options: p.poll_options.clone(),
                    saved_at: p.posted_at,
                }));
            }
            let mut nid = self.next_id.lock().expect("lock");
            let id = PostId(*nid);
            *nid += 1;
            posts.push(MemPost {
                post_id: id,
                author_id,
                reply_to_id: None,
                body: input.body.clone(),
                place: input.place.clone(),
                visibility: input.visibility,
                dept_ids: input.department_ids.clone(),
                is_draft: true,
                is_deleted: false,
                posted_at: now,
                updated_at: None,
                like_count: 0,
                share_count: 0,
                media: Vec::new(),
                poll_options: input.poll_options.clone(),
            });
            Ok(Some(DraftItem {
                post_id: id,
                body: input.body.clone(),
                place: input.place.clone(),
                visibility: input.visibility,
                visibility_department_ids: input.department_ids.clone(),
                poll_options: input.poll_options.clone(),
                saved_at: now,
            }))
        }
        async fn publish_new_post(
            &self,
            author_id: UserId,
            input: &CreatePostInput,
            now: DateTime<Utc>,
        ) -> DomainResult<PostId> {
            let mut nid = self.next_id.lock().expect("lock");
            let id = PostId(*nid);
            *nid += 1;
            let media = input
                .media
                .as_ref()
                .map(|m| {
                    m.storage_paths
                        .iter()
                        .enumerate()
                        .map(|(i, path)| StoredPostMedia {
                            sort_order: (i + 1) as i32,
                            file_kind: m.file_kind,
                            storage_path: path.clone(),
                        })
                        .collect()
                })
                .unwrap_or_default();
            self.posts.lock().expect("lock").push(MemPost {
                post_id: id,
                author_id,
                reply_to_id: None,
                body: input.body.clone(),
                place: input.place.clone(),
                visibility: input.visibility,
                dept_ids: input.department_ids.clone(),
                is_draft: false,
                is_deleted: false,
                posted_at: now,
                updated_at: None,
                like_count: 0,
                share_count: 0,
                media,
                poll_options: input.poll_options.clone(),
            });
            // 本物と同じく、同じ書き込みで操作ログ 9 を残す
            self.ulogs.0.lock().expect("lock").push((
                author_id,
                UserOperation::CreatePost,
                Some(post_log_detail(id)),
            ));
            Ok(id)
        }
        async fn publish_draft_post(
            &self,
            author_id: UserId,
            draft_id: PostId,
            input: &CreatePostInput,
            now: DateTime<Utc>,
        ) -> DomainResult<Option<PostId>> {
            let mut posts = self.posts.lock().expect("lock");
            let Some(p) = posts.iter_mut().find(|p| {
                p.post_id == draft_id && p.author_id == author_id && p.is_draft && !p.is_deleted
            }) else {
                return Ok(None);
            };
            p.is_draft = false;
            p.body = input.body.clone();
            p.place = input.place.clone();
            p.visibility = input.visibility;
            p.dept_ids = input.department_ids.clone();
            p.posted_at = now;
            p.updated_at = None;
            p.poll_options = input.poll_options.clone();
            // 本物と同じく、同じ書き込みで操作ログ 9 を残す
            self.ulogs.0.lock().expect("lock").push((
                author_id,
                UserOperation::CreatePost,
                Some(post_log_detail(draft_id)),
            ));
            Ok(Some(draft_id))
        }
        async fn find_visible_post(
            &self,
            post_id: PostId,
            viewer: &PostViewer,
        ) -> DomainResult<Option<StoredPostItem>> {
            let posts = self.posts.lock().expect("lock");
            let Some(p) =
                posts.iter().find(|p| p.post_id == post_id && !p.is_deleted && !p.is_draft)
            else {
                return Ok(None);
            };
            let parent_author = Self::parent_author_id(&posts, p);
            if !viewer.can_view(p.author_id, p.visibility, &p.dept_ids, parent_author) {
                return Ok(None);
            }
            Ok(Some(self.to_stored(p, viewer, &posts)))
        }
        async fn list_visible_comments(
            &self,
            parent_post_id: PostId,
            viewer: &PostViewer,
        ) -> DomainResult<Vec<StoredPostItem>> {
            let posts = self.posts.lock().expect("lock");
            Ok(posts
                .iter()
                .filter(|p| {
                    p.reply_to_id == Some(parent_post_id)
                        && !p.is_deleted
                        && !p.is_draft
                        && viewer.can_view(
                            p.author_id,
                            p.visibility,
                            &p.dept_ids,
                            Self::parent_author_id(&posts, p),
                        )
                })
                .map(|p| self.to_stored(p, viewer, &posts))
                .collect())
        }
        async fn find_visible_post_meta(
            &self,
            post_id: PostId,
            viewer: &PostViewer,
        ) -> DomainResult<Option<VisiblePostMeta>> {
            let posts = self.posts.lock().expect("lock");
            let Some(p) =
                posts.iter().find(|p| p.post_id == post_id && !p.is_deleted && !p.is_draft)
            else {
                return Ok(None);
            };
            let parent_author = Self::parent_author_id(&posts, p);
            if !viewer.can_view(p.author_id, p.visibility, &p.dept_ids, parent_author) {
                return Ok(None);
            }
            Ok(Some(VisiblePostMeta {
                post_id: p.post_id,
                reply_to_id: p.reply_to_id,
                author_id: p.author_id,
                visibility: p.visibility,
                visibility_department_ids: p.dept_ids.clone(),
            }))
        }
        async fn create_comment(
            &self,
            author_id: UserId,
            parent: &VisiblePostMeta,
            body: &str,
            now: DateTime<Utc>,
        ) -> DomainResult<PostId> {
            let mut nid = self.next_id.lock().expect("lock");
            let id = PostId(*nid);
            *nid += 1;
            self.posts.lock().expect("lock").push(MemPost {
                post_id: id,
                author_id,
                reply_to_id: Some(parent.post_id),
                body: body.to_string(),
                place: None,
                visibility: parent.visibility,
                dept_ids: parent.visibility_department_ids.clone(),
                is_draft: false,
                is_deleted: false,
                posted_at: now,
                updated_at: None,
                like_count: 0,
                share_count: 0,
                media: Vec::new(),
                poll_options: Vec::new(),
            });
            Ok(id)
        }
        async fn toggle_like(
            &self,
            user_id: UserId,
            post_id: PostId,
            _now: DateTime<Utc>,
        ) -> DomainResult<LikeToggleOutcome> {
            let mut likes = self.likes.lock().expect("lock");
            let mut posts = self.posts.lock().expect("lock");
            let p = posts.iter_mut().find(|p| p.post_id == post_id).expect("post");
            let liked = if likes.remove(&(user_id, post_id)) {
                p.like_count = (p.like_count - 1).max(0);
                false
            } else {
                likes.insert((user_id, post_id));
                p.like_count += 1;
                true
            };
            Ok(LikeToggleOutcome { post_id, liked, like_count: p.like_count })
        }
        async fn toggle_share(
            &self,
            user_id: UserId,
            post_id: PostId,
            _now: DateTime<Utc>,
        ) -> DomainResult<ShareToggleOutcome> {
            let mut shares = self.shares.lock().expect("lock");
            let mut posts = self.posts.lock().expect("lock");
            let p = posts.iter_mut().find(|p| p.post_id == post_id).expect("post");
            let shared = if shares.remove(&(user_id, post_id)) {
                p.share_count = (p.share_count - 1).max(0);
                false
            } else {
                shares.insert((user_id, post_id));
                p.share_count += 1;
                true
            };
            Ok(ShareToggleOutcome { post_id, shared, share_count: p.share_count })
        }
        async fn has_poll_option(&self, post_id: PostId, sort_order: i32) -> DomainResult<bool> {
            let posts = self.posts.lock().expect("lock");
            Ok(posts
                .iter()
                .find(|p| p.post_id == post_id)
                .is_some_and(|p| sort_order >= 1 && (sort_order as usize) <= p.poll_options.len()))
        }
        async fn vote_poll(
            &self,
            user_id: UserId,
            post_id: PostId,
            sort_order: i32,
            _now: DateTime<Utc>,
        ) -> DomainResult<(bool, PostPoll)> {
            let inserted = {
                let mut votes = self.votes.lock().expect("lock");
                if let std::collections::hash_map::Entry::Vacant(e) =
                    votes.entry((user_id, post_id))
                {
                    e.insert(sort_order);
                    true
                } else {
                    false
                }
            };
            let viewer = self.viewers.get(&user_id).expect("viewer");
            let posts = self.posts.lock().expect("lock");
            let p = posts.iter().find(|p| p.post_id == post_id).expect("post");
            let stored = self.to_stored(p, viewer, &posts);
            Ok((inserted, stored.poll.expect("poll")))
        }
        async fn find_post_for_delete(
            &self,
            post_id: PostId,
        ) -> DomainResult<Option<PostDeleteTarget>> {
            let posts = self.posts.lock().expect("lock");
            let Some(p) = posts.iter().find(|p| p.post_id == post_id && !p.is_deleted) else {
                return Ok(None);
            };
            Ok(Some(PostDeleteTarget {
                post_id: p.post_id,
                author_id: p.author_id,
                visibility: p.visibility,
                visibility_department_ids: p.dept_ids.clone(),
                parent_author_id: Self::parent_author_id(&posts, p),
                is_draft: p.is_draft,
            }))
        }
        async fn soft_delete_post(
            &self,
            post_id: PostId,
            caller: Principal,
            _deleted_at: DateTime<Utc>,
        ) -> DomainResult<bool> {
            let mut posts = self.posts.lock().expect("lock");
            let mut found = false;
            for p in posts.iter_mut() {
                if (p.post_id == post_id || p.reply_to_id == Some(post_id)) && !p.is_deleted {
                    p.is_deleted = true;
                    if p.post_id == post_id {
                        found = true;
                    }
                }
            }
            if found {
                // 本物と同じく、削除できたときだけ同じ書き込みで操作ログを残す
                match caller {
                    Principal::User(uid) => {
                        self.ulogs.0.lock().expect("lock").push((
                            uid,
                            UserOperation::DeletePost,
                            Some(post_log_detail(post_id)),
                        ));
                    }
                    Principal::Admin(admin_id) => {
                        self.alogs.0.lock().expect("lock").push((
                            admin_id,
                            AdminOperation::DeletePost,
                            post_id.0,
                        ));
                    }
                }
            }
            Ok(found)
        }
    }

    fn setup() -> (PostsDeps, Arc<FakeNotifRepo>, Arc<FakeUserLogs>, Arc<FakeAdminLogs>) {
        let dept1 = Department {
            department_id: DepartmentId(1),
            college: "ITカレッジ".into(),
            department_name: "ITスペシャリスト科".into(),
        };
        let dept2 = Department {
            department_id: DepartmentId(2),
            college: "デザインカレッジ".into(),
            department_name: "グラフィックデザイン科".into(),
        };
        let viewers = vec![
            PostViewer {
                user_id: UserId(1),
                user_type: UserType::Student,
                department_id: Some(DepartmentId(1)),
            },
            PostViewer {
                user_id: UserId(2),
                user_type: UserType::Student,
                department_id: Some(DepartmentId(2)),
            },
            PostViewer { user_id: UserId(3), user_type: UserType::Staff, department_id: None },
        ];
        let mut follows = HashMap::new();
        follows.insert(UserId(2), vec![UserId(1)]);
        follows.insert(UserId(3), vec![UserId(1)]);

        let mut unread = HashSet::new();
        unread.insert(UserId(1));

        let notif = Arc::new(FakeNotifRepo {
            bell_subscribers: vec![UserId(3)],
            sent: Mutex::new(Vec::new()),
        });
        let ulogs = Arc::new(FakeUserLogs(Mutex::new(Vec::new())));
        let alogs = Arc::new(FakeAdminLogs(Mutex::new(Vec::new())));

        let deps = PostsDeps {
            posts: Arc::new(FakePostRepo::new(viewers, ulogs.clone(), alogs.clone())),
            departments: Arc::new(FakeDepartmentRepo(vec![dept1, dept2])),
            follows: Arc::new(FakeFollowRepo(follows)),
            direct_messages: Arc::new(FakeDmRepo(unread)),
            notifications: notif.clone(),
            media_storage: Arc::new(FakeMediaStorage::default()),
            token_generator: Arc::new(SeqTokenGen(Mutex::new(0))),
            user_operation_logs: ulogs.clone(),
            clock: Arc::new(FixedClock(now())),
        };
        (deps, notif, ulogs, alogs)
    }

    #[tokio::test]
    async fn sd04_sd03_sd05_公開範囲限定投稿は範囲外に404を返し教職員と本人には見える() {
        let (deps, notif, ulogs, _) = setup();

        // User 1(学科1)が学科1限定で投稿作成(写真 + アンケート)
        let uploads = issue_upload_urls(
            &deps,
            UserId(1),
            MediaKind::Photo,
            &[UploadFileSpec { content_type: "image/jpeg".into(), size_bytes: 512 }],
        )
        .await
        .expect("upload url");
        assert_eq!(uploads.len(), 1);

        let created = create_post(
            &deps,
            UserId(1),
            CreatePostCommand {
                draft_id: None,
                body: "学科1向けの連絡".into(),
                visibility: PostVisibility::SelectedDepartments,
                department_ids: vec![DepartmentId(1)],
                place: Some("3号館".into()),
                media: Some(NewPostMedia {
                    file_kind: MediaKind::Photo,
                    storage_paths: vec![uploads[0].storage_path.clone()],
                }),
                poll_options: vec!["参加".into(), "不参加".into()],
            },
        )
        .await
        .expect("create post");

        assert_eq!(created.media.len(), 1);
        assert!(created.media[0].url.starts_with("https://storage.test/signed/"));
        assert!(!created.is_edited);
        assert!(created.can_delete);
        // ベル通知(種別5)と操作ログ(種別7)が記録される
        {
            let sent = notif.sent.lock().expect("lock");
            assert_eq!(sent.len(), 1);
            assert_eq!(sent[0].kind, NOTIFICATION_KIND_NEW_POST);
            assert_eq!(sent[0].recipients, vec![UserId(3)]);
            assert_eq!(sent[0].actor, UserId(1));
            assert_eq!(sent[0].post_id, created.post_id);
        }
        assert_eq!(ulogs.0.lock().expect("lock")[0].1, UserOperation::CreatePost);

        // User 1(本人): タイムラインに表示され、未読 DM フラグも返る
        let tl1 =
            list_timeline(&deps, UserId(1), PostFilter::default(), None, None).await.expect("tl1");
        assert_eq!(tl1.posts.len(), 1);
        assert!(tl1.has_unread_dm);

        // User 2(学科2・範囲外): タイムライン・フォロー中・詳細・コメント・いいね・共有・投票・削除すべて不可/404
        let tl2 =
            list_timeline(&deps, UserId(2), PostFilter::default(), None, None).await.expect("tl2");
        assert!(tl2.posts.is_empty());
        assert!(!tl2.has_unread_dm);
        let ftl2 = list_following_timeline(&deps, UserId(2), PostFilter::default(), None, None)
            .await
            .expect("ftl2");
        assert!(ftl2.posts.is_empty());
        let cnt2 = count_posts(&deps, UserId(2), TimelineTab::All, PostFilter::default())
            .await
            .expect("c");
        assert_eq!(cnt2.count, 0);
        assert!(matches!(
            get_post_detail(&deps, UserId(2), created.post_id).await,
            Err(DomainError::NotFound)
        ));
        assert!(matches!(
            create_comment(&deps, UserId(2), created.post_id, "見えないはず").await,
            Err(DomainError::NotFound)
        ));
        assert!(matches!(
            toggle_like(&deps, UserId(2), created.post_id).await,
            Err(DomainError::NotFound)
        ));
        assert!(matches!(
            toggle_share(&deps, UserId(2), created.post_id).await,
            Err(DomainError::NotFound)
        ));
        assert!(matches!(
            vote_poll(&deps, UserId(2), created.post_id, 1).await,
            Err(DomainError::NotFound)
        ));
        assert!(matches!(
            delete_post(&deps, Principal::User(UserId(2)), created.post_id).await,
            Err(DomainError::NotFound)
        ));

        // User 3(教職員): すべて閲覧・コメント・リアクションでき、他人の投稿削除は 403
        let detail3 = get_post_detail(&deps, UserId(3), created.post_id).await.expect("detail3");
        assert_eq!(detail3.post.post_id, created.post_id);
        let comment =
            create_comment(&deps, UserId(3), created.post_id, "確認しました").await.expect("cmt");
        assert_eq!(comment.visibility, PostVisibility::SelectedDepartments);
        assert_eq!(comment.visibility_department_ids, vec![DepartmentId(1)]);
        // 範囲外の User 2 からはコメント自体も 404
        assert!(matches!(
            get_post_detail(&deps, UserId(2), comment.post_id).await,
            Err(DomainError::NotFound)
        ));
        assert!(matches!(
            delete_post(&deps, Principal::User(UserId(3)), created.post_id).await,
            Err(DomainError::Forbidden)
        ));
    }

    #[tokio::test]
    async fn sd04_下書き保存と公開は公開先学科を保持し編集済みにしない() {
        let (deps, _, _, _) = setup();
        let draft = save_draft(
            &deps,
            UserId(1),
            SaveDraftCommand {
                draft_id: None,
                body: "書きかけ".into(),
                visibility: PostVisibility::SelectedDepartments,
                department_ids: vec![DepartmentId(2)],
                place: Some("図書館".into()),
                poll_options: vec!["A".into(), "B".into()],
            },
        )
        .await
        .expect("save draft");

        let drafts = list_drafts(&deps, UserId(1)).await.expect("list drafts");
        assert_eq!(drafts.len(), 1);
        assert_eq!(drafts[0].visibility_department_ids, vec![DepartmentId(2)]);

        // 下書きは詳細取得では 404
        assert!(matches!(
            get_post_detail(&deps, UserId(1), draft.post_id).await,
            Err(DomainError::NotFound)
        ));

        let published = create_post(
            &deps,
            UserId(1),
            CreatePostCommand {
                draft_id: Some(draft.post_id),
                body: "完成した本文".into(),
                visibility: PostVisibility::SelectedDepartments,
                department_ids: vec![DepartmentId(2)],
                place: Some("図書館".into()),
                media: None,
                poll_options: vec!["A".into(), "B".into()],
            },
        )
        .await
        .expect("publish draft");

        assert_eq!(published.post_id, draft.post_id);
        assert!(!published.is_edited);
        assert!(published.updated_at.is_none());
        assert!(list_drafts(&deps, UserId(1)).await.expect("empty").is_empty());
    }

    #[tokio::test]
    async fn sd39_sd41_いいね共有投票と管理者および本人の論理削除が動く() {
        let (deps, notif, ulogs, alogs) = setup();
        let post = create_post(
            &deps,
            UserId(1),
            CreatePostCommand {
                draft_id: None,
                body: "全学投稿".into(),
                visibility: PostVisibility::WholeCampus,
                department_ids: vec![],
                place: None,
                media: None,
                poll_options: vec!["賛成".into(), "反対".into()],
            },
        )
        .await
        .expect("create");

        // いいね登録 → 取り消し
        let l1 = toggle_like(&deps, UserId(2), post.post_id).await.expect("like");
        assert!(l1.liked);
        assert_eq!(l1.like_count, 1);
        let l2 = toggle_like(&deps, UserId(2), post.post_id).await.expect("unlike");
        assert!(!l2.liked);
        assert_eq!(l2.like_count, 0);

        // 共有登録 → 取り消し
        let s1 = toggle_share(&deps, UserId(2), post.post_id).await.expect("share");
        assert!(s1.shared);
        assert_eq!(s1.share_count, 1);
        let s2 = toggle_share(&deps, UserId(2), post.post_id).await.expect("unshare");
        assert!(!s2.shared);
        assert_eq!(s2.share_count, 0);

        // 通知は登録時のみ(like 1 回 + share 1 回 + new post 1 回 = 3 回)
        let kinds: Vec<i32> = notif.sent.lock().expect("lock").iter().map(|n| n.kind).collect();
        assert_eq!(
            kinds,
            vec![NOTIFICATION_KIND_NEW_POST, NOTIFICATION_KIND_LIKE, NOTIFICATION_KIND_SHARE]
        );

        // 投票: 1 回目は成功・ログ記録、2 回目は already_voted = true でログを増やさない
        let v1 = vote_poll(&deps, UserId(2), post.post_id, 1).await.expect("v1");
        assert!(!v1.already_voted);
        assert_eq!(v1.poll.total_votes, 1);
        assert_eq!(v1.poll.my_vote, Some(1));

        let log_count_after_v1 = ulogs.0.lock().expect("lock").len();
        let v2 = vote_poll(&deps, UserId(2), post.post_id, 2).await.expect("v2");
        assert!(v2.already_voted);
        assert_eq!(v2.poll.my_vote, Some(1));
        assert_eq!(ulogs.0.lock().expect("lock").len(), log_count_after_v1);

        // sd41: 管理者による削除は管理者操作ログ(種別 10: 投稿の削除)に記録される
        let del = delete_post(&deps, Principal::Admin(AdminId(7)), post.post_id)
            .await
            .expect("admin delete");
        assert_eq!(del.status, "deleted");
        assert_eq!(
            alogs.0.lock().expect("lock").as_slice(),
            &[(AdminId(7), AdminOperation::DeletePost, post.post_id.0)]
        );

        // 削除後は詳細取得が 404
        assert!(matches!(
            get_post_detail(&deps, UserId(1), post.post_id).await,
            Err(DomainError::NotFound)
        ));
    }

    fn photo_post(paths: &[&str]) -> CreatePostCommand {
        CreatePostCommand {
            draft_id: None,
            body: "写真つきの投稿".into(),
            visibility: PostVisibility::WholeCampus,
            department_ids: vec![],
            place: None,
            media: Some(NewPostMedia {
                file_kind: MediaKind::Photo,
                storage_paths: paths.iter().map(|p| p.to_string()).collect(),
            }),
            poll_options: vec![],
        }
    }

    #[tokio::test]
    async fn sd03_sd05_署名できない添付が1件あってもその添付だけ外して一覧と詳細を返す() {
        let (mut deps, _, _, _) = setup();
        let storage = Arc::new(FakeMediaStorage {
            unsignable: HashSet::from(["posts/1/b.jpg".to_string()]),
            ..Default::default()
        });
        deps.media_storage = storage.clone();

        let first = create_post(&deps, UserId(1), photo_post(&["posts/1/a.jpg", "posts/1/b.jpg"]))
            .await
            .expect("create 1");
        assert_eq!(first.media.len(), 1, "作成直後の応答でも署名できない添付だけ外す");
        let second =
            create_post(&deps, UserId(1), photo_post(&["posts/1/c.jpg"])).await.expect("create 2");

        *storage.download_calls.lock().expect("lock") = 0;
        let tl = list_timeline(&deps, UserId(2), PostFilter::default(), None, None)
            .await
            .expect("1 件の署名失敗で一覧全体をエラーにしない");
        assert_eq!(tl.posts.len(), 2);
        assert_eq!(
            *storage.download_calls.lock().expect("lock"),
            1,
            "1 ページ分をまとめて 1 回で署名する"
        );
        let first_in_tl = tl.posts.iter().find(|p| p.post_id == first.post_id).expect("first");
        let urls: Vec<&str> = first_in_tl.media.iter().map(|m| m.url.as_str()).collect();
        assert_eq!(urls, vec!["https://storage.test/signed/posts/1/a.jpg"]);
        assert_eq!(first_in_tl.media[0].sort_order, 1);
        let second_in_tl = tl.posts.iter().find(|p| p.post_id == second.post_id).expect("second");
        assert_eq!(second_in_tl.media.len(), 1);

        let detail = get_post_detail(&deps, UserId(2), first.post_id).await.expect("detail");
        assert_eq!(detail.post.media.len(), 1);
    }

    #[tokio::test]
    async fn sd04_投稿時にアップロードされていないか上限を超える添付は400で断る() {
        let (mut deps, _, _, _) = setup();
        let mut objects = HashMap::new();
        objects.insert("posts/1/missing.jpg".to_string(), None);
        objects.insert(
            "posts/1/big.jpg".to_string(),
            Some(StoredObjectInfo {
                size_bytes: MAX_PHOTO_BYTES + 1,
                content_type: Some("image/jpeg".into()),
            }),
        );
        objects.insert(
            "posts/1/video.jpg".to_string(),
            Some(StoredObjectInfo { size_bytes: 1024, content_type: Some("video/mp4".into()) }),
        );
        objects.insert(
            "posts/1/html.jpg".to_string(),
            Some(StoredObjectInfo { size_bytes: 1024, content_type: Some("text/html".into()) }),
        );
        deps.media_storage = Arc::new(FakeMediaStorage { objects, ..Default::default() });

        let missing =
            create_post(&deps, UserId(1), photo_post(&["posts/1/ok.jpg", "posts/1/missing.jpg"]))
                .await;
        assert!(
            matches!(&missing, Err(DomainError::Invalid(m)) if m.contains("アップロードされていない")),
            "{missing:?}"
        );
        let big = create_post(&deps, UserId(1), photo_post(&["posts/1/big.jpg"])).await;
        assert!(matches!(&big, Err(DomainError::Invalid(m)) if m.contains("上限")), "{big:?}");
        for path in ["posts/1/video.jpg", "posts/1/html.jpg"] {
            let wrong = create_post(&deps, UserId(1), photo_post(&[path])).await;
            assert!(
                matches!(&wrong, Err(DomainError::Invalid(m)) if m.contains("形式")),
                "{wrong:?}"
            );
        }

        // どれも保存されていない
        let tl =
            list_timeline(&deps, UserId(1), PostFilter::default(), None, None).await.expect("tl");
        assert!(tl.posts.is_empty());
        // 置いてあって上限内なら通る
        let ok = create_post(&deps, UserId(1), photo_post(&["posts/1/ok.jpg"])).await.expect("ok");
        assert_eq!(ok.media.len(), 1);
    }

    #[tokio::test]
    async fn sd05_コメントへのコメントは400で断る() {
        let (deps, notif, ulogs, _) = setup();
        let post = create_post(
            &deps,
            UserId(1),
            CreatePostCommand {
                draft_id: None,
                body: "全学投稿".into(),
                visibility: PostVisibility::WholeCampus,
                department_ids: vec![],
                place: None,
                media: None,
                poll_options: vec![],
            },
        )
        .await
        .expect("create");
        let comment = create_comment(&deps, UserId(2), post.post_id, "コメント").await.expect("c");
        let notif_before = notif.sent.lock().expect("lock").len();
        let logs_before = ulogs.0.lock().expect("lock").len();

        let reply = create_comment(&deps, UserId(1), comment.post_id, "返信の返信").await;
        assert!(
            matches!(&reply, Err(DomainError::Invalid(m)) if m == "コメントには返信できない"),
            "{reply:?}"
        );
        // 何も登録・通知・記録していない
        let detail = get_post_detail(&deps, UserId(1), post.post_id).await.expect("detail");
        assert_eq!(detail.comments.len(), 1);
        assert_eq!(notif.sent.lock().expect("lock").len(), notif_before);
        assert_eq!(ulogs.0.lock().expect("lock").len(), logs_before);
    }

    #[tokio::test]
    async fn sd03_sd05_投稿者とコメント投稿者のアイコンも添付と1回の一括署名で変換する() {
        let (mut deps, _, ulogs, alogs) = setup();
        let posts_repo = Arc::new(FakePostRepo::new(
            vec![
                PostViewer {
                    user_id: UserId(1),
                    user_type: UserType::Student,
                    department_id: Some(DepartmentId(1)),
                },
                PostViewer {
                    user_id: UserId(2),
                    user_type: UserType::Student,
                    department_id: Some(DepartmentId(1)),
                },
            ],
            ulogs,
            alogs,
        ));
        {
            let mut icons = posts_repo.author_icons.lock().expect("lock");
            icons.insert(UserId(1), "profiles/1/icon.png".into());
            icons.insert(UserId(2), "profiles/2/missing.png".into());
        }
        let storage = Arc::new(FakeMediaStorage {
            unsignable: HashSet::from(["profiles/2/missing.png".to_string()]),
            ..Default::default()
        });
        deps.posts = posts_repo;
        deps.media_storage = storage.clone();

        let p1 = create_post(&deps, UserId(1), photo_post(&["posts/1/a.jpg"])).await.expect("p1");
        assert_eq!(
            p1.author.icon_url.as_deref(),
            Some("https://storage.test/signed/profiles/1/icon.png")
        );
        let c1 = create_comment(&deps, UserId(2), p1.post_id, "アイコン欠損コメント")
            .await
            .expect("comment");
        assert_eq!(c1.author.icon_url, None, "署名できないアイコンは None に落とす");

        // タイムライン一覧で添付と投稿者アイコンを 1 回のバッチで署名
        *storage.download_calls.lock().expect("lock") = 0;
        let tl =
            list_timeline(&deps, UserId(1), PostFilter::default(), None, None).await.expect("tl");
        assert_eq!(*storage.download_calls.lock().expect("lock"), 1);
        assert_eq!(
            tl.posts[0].author.icon_url.as_deref(),
            Some("https://storage.test/signed/profiles/1/icon.png")
        );
        assert_eq!(tl.posts[0].media[0].url, "https://storage.test/signed/posts/1/a.jpg");

        // 投稿詳細でも本体とコメントをまとめて 1 回のバッチで署名
        *storage.download_calls.lock().expect("lock") = 0;
        let detail = get_post_detail(&deps, UserId(1), p1.post_id).await.expect("detail");
        assert_eq!(*storage.download_calls.lock().expect("lock"), 1);
        assert_eq!(
            detail.post.author.icon_url.as_deref(),
            Some("https://storage.test/signed/profiles/1/icon.png")
        );
        assert_eq!(detail.comments[0].author.icon_url, None);
    }

    #[tokio::test]
    async fn sd03_sd05_一括署名自体が失敗しても一覧と詳細を500にせず画像なしで返す() {
        let (mut deps, _, ulogs, alogs) = setup();
        let posts_repo = Arc::new(FakePostRepo::new(
            vec![
                PostViewer {
                    user_id: UserId(1),
                    user_type: UserType::Student,
                    department_id: Some(DepartmentId(1)),
                },
                PostViewer {
                    user_id: UserId(2),
                    user_type: UserType::Student,
                    department_id: Some(DepartmentId(1)),
                },
            ],
            ulogs,
            alogs,
        ));
        {
            let mut icons = posts_repo.author_icons.lock().expect("lock");
            icons.insert(UserId(1), "profiles/1/icon.png".into());
            icons.insert(UserId(2), "profiles/2/icon.png".into());
        }
        deps.posts = posts_repo;
        deps.media_storage =
            Arc::new(FakeMediaStorage { fail_download: true, ..Default::default() });

        let p1 = create_post(&deps, UserId(1), photo_post(&["posts/1/a.jpg"]))
            .await
            .expect("create_post ok even when download signing fails");
        assert!(p1.media.is_empty());
        assert_eq!(p1.author.icon_url, None);

        let c1 = create_comment(&deps, UserId(2), p1.post_id, "署名失敗コメント")
            .await
            .expect("create_comment ok");
        assert_eq!(c1.author.icon_url, None);

        let tl = list_timeline(&deps, UserId(1), PostFilter::default(), None, None)
            .await
            .expect("list_timeline falls back instead of 500");
        assert_eq!(tl.posts.len(), 1);
        assert!(tl.posts[0].media.is_empty());
        assert_eq!(tl.posts[0].author.icon_url, None);

        let detail = get_post_detail(&deps, UserId(1), p1.post_id)
            .await
            .expect("get_post_detail falls back instead of 500");
        assert!(detail.post.media.is_empty());
        assert_eq!(detail.post.author.icon_url, None);
        assert_eq!(detail.comments.len(), 1);
        assert_eq!(detail.comments[0].author.icon_url, None);
    }

    #[tokio::test]
    async fn sd03_sd05_profiles配下以外の投稿者アイコン値はそのまま返さずnoneにする() {
        let (mut deps, _, ulogs, alogs) = setup();
        let posts_repo = Arc::new(FakePostRepo::new(
            vec![
                PostViewer {
                    user_id: UserId(1),
                    user_type: UserType::Student,
                    department_id: Some(DepartmentId(1)),
                },
                PostViewer {
                    user_id: UserId(2),
                    user_type: UserType::Student,
                    department_id: Some(DepartmentId(1)),
                },
            ],
            ulogs,
            alogs,
        ));
        {
            let mut icons = posts_repo.author_icons.lock().expect("lock");
            icons.insert(UserId(1), "https://example.com/external.png".into());
            icons.insert(UserId(2), "events/2/not-profile.png".into());
        }
        let storage = Arc::new(FakeMediaStorage::default());
        deps.posts = posts_repo;
        deps.media_storage = storage.clone();

        let p1 = create_post(
            &deps,
            UserId(1),
            CreatePostCommand {
                draft_id: None,
                body: "外部アイコン投稿".into(),
                visibility: PostVisibility::WholeCampus,
                department_ids: vec![],
                place: None,
                media: None,
                poll_options: vec![],
            },
        )
        .await
        .expect("create post");
        assert_eq!(p1.author.icon_url, None);

        let c1 = create_comment(&deps, UserId(2), p1.post_id, "外部アイコンコメント")
            .await
            .expect("create comment");
        assert_eq!(c1.author.icon_url, None);

        let tl =
            list_timeline(&deps, UserId(1), PostFilter::default(), None, None).await.expect("tl");
        assert_eq!(tl.posts[0].author.icon_url, None);

        let detail = get_post_detail(&deps, UserId(1), p1.post_id).await.expect("detail");
        assert_eq!(detail.post.author.icon_url, None);
        assert_eq!(detail.comments[0].author.icon_url, None);
        assert_eq!(
            *storage.download_calls.lock().expect("lock"),
            0,
            "profiles/ 配下以外の値は署名APIを呼ばない"
        );
    }
}
