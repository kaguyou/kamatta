//! 交流機能のユースケース(sd19 プロフィール・sd20 プロフィール編集・sd21 フォロー一覧・
//! sd22 ユーザープロフィール・sd16 通知・sd06 通報)。
//! domain の trait だけに依存し、SQL や HTTP の詳細は持たない(ARCHITECTURE.md §2)。
use std::sync::Arc;

use crate::domain::auto_login_token::TokenGenerator;
use crate::domain::clock::Clock;
use crate::domain::error::{DomainError, DomainResult};
use crate::domain::media::{
    IssuedUploadUrl, MediaKind, MediaStorage, UploadFileSpec, is_profile_storage_path,
    validate_profile_image_ref, validate_stored_object, validate_upload_request,
};
use crate::domain::post::{
    PostId, PostItem, PostMediaItem, PostRepo, StoredPostItem, normalize_limit_offset,
    validate_published_body,
};
use crate::domain::report::{ReportReason, ReportTargetType};
use crate::domain::social::{
    CreateReportInput, CreateReportOutcome, EditableProfile, FollowFilter, FollowListOutcome,
    FollowRepo, FollowTab, FollowToggleOutcome, FollowUserItem, NotificationFilter,
    NotificationItem, NotificationListOutcome, NotificationRepo, OtherUserProfileOutcome,
    OwnProfileOutcome, PinPostOutcome, ReportRepo, ReportTargetPreview, SharedPostsOutcome,
    SocialProfileRepo, StoredUserProfile, UpdateProfileInput, UserNotificationSettingRepo,
    UserNotificationToggleOutcome, UserProfileDetail, validate_bio, validate_display_name,
    validate_profile_grade, validate_report_detail,
};
use crate::domain::user::{UserId, UserType};
use crate::domain::user_operation_log::{UserOperation, UserOperationLogRepo};

/// sd19・20・21・22・16・06 の依存(entry で組み立て、`AppState` から `FromRef` で渡す: ADR-0085)。
#[derive(Clone)]
pub struct SocialDeps {
    pub posts: Arc<dyn PostRepo>,
    pub profiles: Arc<dyn SocialProfileRepo>,
    pub follows: Arc<dyn FollowRepo>,
    pub user_notifications: Arc<dyn UserNotificationSettingRepo>,
    pub notifications: Arc<dyn NotificationRepo>,
    pub reports: Arc<dyn ReportRepo>,
    pub media_storage: Arc<dyn MediaStorage>,
    pub token_generator: Arc<dyn TokenGenerator>,
    pub user_operation_logs: Arc<dyn UserOperationLogRepo>,
    pub clock: Arc<dyn Clock>,
}

/// sd20-20: プロフィール更新コマンド。
#[derive(Debug, Clone)]
pub struct UpdateProfileCommand {
    pub display_name: String,
    pub grade: Option<i32>,
    pub bio: Option<String>,
    pub icon_url: Option<String>,
    pub header_url: Option<String>,
}

/// sd06-20: 通報登録コマンド。
#[derive(Debug, Clone)]
pub struct CreateReportCommand {
    pub target_type: ReportTargetType,
    pub target_id: i64,
    pub reason: i32,
    pub detail: Option<String>,
}

// === sd19 プロフィール画面 ================================================================

/// sd19-2〜9: 自分のプロフィールと自分の投稿一覧(固定した投稿を先頭)を取得する。
pub async fn get_own_profile(
    deps: &SocialDeps,
    user_id: UserId,
    limit: Option<i64>,
    offset: Option<i64>,
) -> DomainResult<OwnProfileOutcome> {
    let (limit, offset) = normalize_limit_offset(limit, offset)?;
    let viewer = deps.posts.find_viewer(user_id).await?.ok_or(DomainError::Unauthorized)?;
    // sd19-3〜5: プロフィールを取得する
    let stored_profile =
        deps.profiles.find_active_profile(user_id).await?.ok_or(DomainError::Unauthorized)?;
    // sd19-6〜8: 自分の投稿を取得する(固定した投稿を先頭)
    let stored_posts = deps.profiles.list_author_posts(user_id, &viewer, limit, offset).await?;
    let post_count = deps.profiles.count_author_posts(user_id, &viewer).await?;

    let profile = hydrate_profile(deps, stored_profile, post_count).await;
    let posts = sign_post_list(deps, user_id, stored_posts).await;
    Ok(OwnProfileOutcome { profile, posts })
}

/// sd19-19〜24: 自分が共有した投稿一覧を取得する。
pub async fn list_own_shared_posts(
    deps: &SocialDeps,
    user_id: UserId,
    limit: Option<i64>,
    offset: Option<i64>,
) -> DomainResult<SharedPostsOutcome> {
    let (limit, offset) = normalize_limit_offset(limit, offset)?;
    let viewer = deps.posts.find_viewer(user_id).await?.ok_or(DomainError::Unauthorized)?;
    // sd19-21〜23: 自分が共有した投稿を取得する
    let stored = deps.profiles.list_shared_posts(user_id, &viewer, limit, offset).await?;
    let posts = sign_post_list(deps, user_id, stored).await;
    Ok(SharedPostsOutcome { posts })
}

/// sd19-28〜35: 自分の公開済み投稿の本文を編集する(`updated_at` を更新して編集済み扱いにする)。
pub async fn edit_post(
    deps: &SocialDeps,
    user_id: UserId,
    post_id: PostId,
    body: &str,
) -> DomainResult<PostItem> {
    let body = validate_published_body(body)?;
    let viewer = deps.posts.find_viewer(user_id).await?.ok_or(DomainError::Unauthorized)?;
    let target = deps
        .profiles
        .find_post_for_author_action(post_id, &viewer)
        .await?
        .ok_or(DomainError::NotFound)?;
    if target.author_id != user_id {
        return Err(DomainError::Forbidden);
    }

    let now = deps.clock.now();
    // sd19-29〜31: 投稿を更新する
    if !deps.profiles.update_post_body(post_id, &body, now).await? {
        return Err(DomainError::NotFound);
    }

    // sd19-32〜34: 投稿の編集を記録する
    let detail = format!("post_id={}", post_id.0);
    deps.user_operation_logs.record(user_id, UserOperation::EditPost, Some(&detail), now).await?;

    let stored = deps
        .posts
        .find_visible_post(post_id, &viewer)
        .await?
        .ok_or_else(|| DomainError::Internal("更新した投稿の取得に失敗".into()))?;
    sign_post_list(deps, user_id, vec![stored])
        .await
        .into_iter()
        .next()
        .ok_or_else(|| DomainError::Internal("更新した投稿の変換に失敗".into()))
}

/// sd19-37〜41: 自分のトップレベル投稿の固定状態を切り替える(`updated_at` は変更しない)。
pub async fn toggle_pin_post(
    deps: &SocialDeps,
    user_id: UserId,
    post_id: PostId,
) -> DomainResult<PinPostOutcome> {
    let viewer = deps.posts.find_viewer(user_id).await?.ok_or(DomainError::Unauthorized)?;
    let target = deps
        .profiles
        .find_post_for_author_action(post_id, &viewer)
        .await?
        .ok_or(DomainError::NotFound)?;
    if target.author_id != user_id {
        return Err(DomainError::Forbidden);
    }
    if target.reply_to_id.is_some() {
        return Err(DomainError::Invalid("コメントは固定できません".into()));
    }

    // sd19-38〜40: 固定の状態を更新する
    let is_pinned = deps.profiles.toggle_post_pin(post_id).await?.ok_or(DomainError::NotFound)?;
    Ok(PinPostOutcome { post_id, is_pinned })
}

// === sd20 プロフィール編集画面 ============================================================

/// sd20-2〜8: プロフィール編集画面の初期情報を取得する。
pub async fn get_editable_profile(
    deps: &SocialDeps,
    user_id: UserId,
) -> DomainResult<EditableProfile> {
    // sd20-3〜5: プロフィールを取得する
    let stored =
        deps.profiles.find_active_profile(user_id).await?.ok_or(DomainError::Unauthorized)?;
    let icon_storage_path = stored.icon_url.clone();
    let header_storage_path = stored.header_url.clone();
    let resolved =
        resolve_optional_urls(deps, &[icon_storage_path.clone(), header_storage_path.clone()])
            .await;
    let available_grades = match stored.user_type {
        UserType::Student => vec![1, 2, 3, 4],
        UserType::Staff => Vec::new(),
    };
    Ok(EditableProfile {
        user_id: stored.user_id,
        display_name: stored.display_name,
        user_type: stored.user_type,
        college: stored.college,
        department_name: stored.department_name,
        grade: stored.grade,
        bio: stored.bio,
        icon_url: resolved.first().cloned().flatten(),
        icon_storage_path,
        header_url: resolved.get(1).cloned().flatten(),
        header_storage_path,
        available_grades,
    })
}

/// sd20-16〜18: プロフィール画像(アイコン・ヘッダー)の一時アップロード URL を発行する(ADR-0016・ADR-0069)。
pub async fn issue_profile_image_upload_url(
    deps: &SocialDeps,
    user_id: UserId,
    file: &UploadFileSpec,
) -> DomainResult<IssuedUploadUrl> {
    // sd20-17: 種類・件数・容量を確認する(写真 1 枚分)
    let extensions = validate_upload_request(MediaKind::Photo, std::slice::from_ref(file))?;
    let ext = extensions[0];
    let rand = deps.token_generator.generate()?;
    let key_token: String = rand.as_str().chars().take(32).collect();
    let storage_path = format!("profiles/{}/{}.{}", user_id.0, key_token, ext);
    // sd20-18: 一時アップロード URL を発行する
    deps.media_storage
        .issue_upload_url(&storage_path, file.content_type.trim(), MediaKind::Photo.max_bytes())
        .await
}

/// sd20-20〜27: プロフィールを更新する(名前・学年・自己紹介・画像アドレス。カレッジ・学科は編集不可)。
pub async fn update_profile(
    deps: &SocialDeps,
    user_id: UserId,
    cmd: UpdateProfileCommand,
) -> DomainResult<UserProfileDetail> {
    let current =
        deps.profiles.find_active_profile(user_id).await?.ok_or(DomainError::Unauthorized)?;
    let display_name = validate_display_name(&cmd.display_name)?;
    let grade = validate_profile_grade(current.user_type, cmd.grade)?;
    let bio = validate_bio(cmd.bio.as_deref())?;

    let icon_url =
        verify_profile_image(deps, user_id, cmd.icon_url.as_deref(), current.icon_url.as_deref())
            .await?;
    let header_url = verify_profile_image(
        deps,
        user_id,
        cmd.header_url.as_deref(),
        current.header_url.as_deref(),
    )
    .await?;

    let input = UpdateProfileInput { display_name, grade, bio, icon_url, header_url };
    // sd20-21〜23: プロフィールを更新する
    if !deps.profiles.update_profile(user_id, &input).await? {
        return Err(DomainError::NotFound);
    }

    // sd20-24〜26: プロフィールの編集を記録する
    let now = deps.clock.now();
    deps.user_operation_logs.record(user_id, UserOperation::EditProfile, None, now).await?;

    let viewer = deps.posts.find_viewer(user_id).await?.ok_or(DomainError::Unauthorized)?;
    let updated = deps
        .profiles
        .find_active_profile(user_id)
        .await?
        .ok_or_else(|| DomainError::Internal("更新したプロフィールの取得に失敗".into()))?;
    let post_count = deps.profiles.count_author_posts(user_id, &viewer).await?;
    Ok(hydrate_profile(deps, updated, post_count).await)
}

async fn verify_profile_image(
    deps: &SocialDeps,
    user_id: UserId,
    requested: Option<&str>,
    current: Option<&str>,
) -> DomainResult<Option<String>> {
    // sd20-16〜20: 受け付けるのは本人の保存先パス(profiles/{user_id}/…)か空だけ(外の URL は断る)
    let Some(path) = validate_profile_image_ref(user_id, requested)? else {
        return Ok(None);
    };
    // すでに保存済みのパスをそのまま維持する場合は再検証を省き、新しく変えたときだけ stat で確かめる(ADR-0069)
    if current != Some(path.as_str()) {
        let info = deps.media_storage.stat(&path).await?.ok_or_else(|| {
            DomainError::Invalid(format!("画像ファイルがアップロードされていない: {path}"))
        })?;
        validate_stored_object(MediaKind::Photo, &path, &info)?;
    }
    Ok(Some(path))
}

// === sd21 フォロー一覧画面 ================================================================

/// sd21-2〜27: 指定ユーザーのフォロー中/フォロワー一覧を取得する(名前検索・所属絞り込み対応)。
pub async fn list_follows(
    deps: &SocialDeps,
    viewer_id: UserId,
    target_user_id: UserId,
    tab: FollowTab,
    filter: FollowFilter,
    limit: Option<i64>,
    offset: Option<i64>,
) -> DomainResult<FollowListOutcome> {
    let (limit, offset) = normalize_limit_offset(limit, offset)?;
    let target =
        deps.profiles.find_active_profile(target_user_id).await?.ok_or(DomainError::NotFound)?;

    // sd21-3〜26: フォロー中・フォロワーのユーザー一覧を取得する
    let rows =
        deps.follows.list_follows(target_user_id, viewer_id, tab, &filter, limit, offset).await?;
    let icon_inputs: Vec<Option<String>> = rows.iter().map(|r| r.icon_url.clone()).collect();
    let resolved_icons = resolve_optional_urls(deps, &icon_inputs).await;

    let users = rows
        .into_iter()
        .zip(resolved_icons)
        .map(|(row, icon_url)| {
            let is_self = row.user_id == viewer_id;
            let is_mutual = !is_self && row.is_following && row.is_followed_by;
            FollowUserItem {
                user_id: row.user_id,
                display_name: row.display_name,
                user_type: row.user_type,
                college: row.college,
                department_name: row.department_name,
                grade: row.grade,
                icon_url,
                is_self,
                is_following: row.is_following,
                is_followed_by: row.is_followed_by,
                is_mutual,
            }
        })
        .collect();

    Ok(FollowListOutcome {
        user_id: target.user_id,
        display_name: target.display_name,
        following_count: target.following_count,
        follower_count: target.follower_count,
        tab,
        users,
    })
}

// === sd22 ユーザープロフィール画面 ========================================================

/// sd22-2〜19: 他ユーザーのプロフィール・フォロー状態・相手別通知設定・公開範囲内投稿一覧を取得する。
pub async fn get_user_profile(
    deps: &SocialDeps,
    viewer_id: UserId,
    target_user_id: UserId,
    limit: Option<i64>,
    offset: Option<i64>,
) -> DomainResult<OtherUserProfileOutcome> {
    let (limit, offset) = normalize_limit_offset(limit, offset)?;
    let viewer = deps.posts.find_viewer(viewer_id).await?.ok_or(DomainError::Unauthorized)?;
    // sd22-3〜5: プロフィールを取得する
    let stored_profile =
        deps.profiles.find_active_profile(target_user_id).await?.ok_or(DomainError::NotFound)?;

    let is_self = viewer_id == target_user_id;
    // sd22-6〜8: 自分がフォローしているかを取得する
    let (is_following, is_followed_by) = if is_self {
        (false, false)
    } else {
        deps.follows.find_relationship(viewer_id, target_user_id).await?
    };
    // sd22-9〜11: このユーザーの通知をオンにしているかを取得する
    let notify_enabled = if is_self {
        false
    } else {
        deps.user_notifications.is_enabled(viewer_id, target_user_id).await?
    };
    // sd22-12〜14: 公開範囲内の投稿だけを取得する
    let stored_posts =
        deps.profiles.list_author_posts(target_user_id, &viewer, limit, offset).await?;
    let post_count = deps.profiles.count_author_posts(target_user_id, &viewer).await?;

    let profile = hydrate_profile(deps, stored_profile, post_count).await;
    let posts = sign_post_list(deps, viewer_id, stored_posts).await;

    Ok(OtherUserProfileOutcome {
        profile,
        is_self,
        is_following,
        is_followed_by,
        notify_enabled,
        posts,
    })
}

/// sd21-31〜46・sd22-27〜42: フォローを切り替える。
/// 解除は物理削除、件数 ±1・フォロー通知・操作ログ(種別 17)は 1 Tx(ADR-0009・0011・0086 の形 1)。
pub async fn toggle_follow(
    deps: &SocialDeps,
    viewer_id: UserId,
    target_user_id: UserId,
) -> DomainResult<FollowToggleOutcome> {
    if viewer_id == target_user_id {
        return Err(DomainError::Invalid("自分自身はフォローできません".into()));
    }
    deps.profiles.find_active_profile(target_user_id).await?.ok_or(DomainError::NotFound)?;

    let now = deps.clock.now();
    // sd21-32〜45・sd22-28〜41: フォロー登録/解除 + 件数更新 + 新規フォローの通知 + 操作ログ(1 Tx)。
    // この間に相手が削除・停止されていたら、repo が NotFound を返す
    let outcome = deps.follows.toggle_follow(viewer_id, target_user_id, now).await?;
    Ok(outcome)
}

/// sd22-44〜53: 相手別通知(ベル)のオン・オフを切り替える。
pub async fn toggle_user_notification(
    deps: &SocialDeps,
    viewer_id: UserId,
    target_user_id: UserId,
) -> DomainResult<UserNotificationToggleOutcome> {
    if viewer_id == target_user_id {
        return Err(DomainError::Invalid("自分自身には相手別通知を設定できません".into()));
    }
    deps.profiles.find_active_profile(target_user_id).await?.ok_or(DomainError::NotFound)?;

    let now = deps.clock.now();
    // sd22-45〜49: 相手別通知設定の登録/解除を切り替える
    let notify_enabled = deps.user_notifications.toggle(viewer_id, target_user_id, now).await?;

    // sd22-50〜52: 通知のオン・オフを記録する
    let detail =
        format!("{}:user_id={}", if notify_enabled { "on" } else { "off" }, target_user_id.0);
    deps.user_operation_logs
        .record(viewer_id, UserOperation::ToggleUserNotification, Some(&detail), now)
        .await?;

    Ok(UserNotificationToggleOutcome { user_id: target_user_id, notify_enabled })
}

// === sd16 通知画面 ========================================================================

/// sd16-2〜10: 自分宛ての通知一覧を取得し、取得した未読通知を既読にする。
pub async fn list_notifications(
    deps: &SocialDeps,
    user_id: UserId,
    filter: NotificationFilter,
    limit: Option<i64>,
    offset: Option<i64>,
) -> DomainResult<NotificationListOutcome> {
    let (limit, offset) = normalize_limit_offset(limit, offset)?;
    // sd16-3〜8: 自分宛ての通知を取得し既読にする
    let (rows, marked_read_count) =
        deps.notifications.list_and_mark_read(user_id, filter, limit, offset).await?;

    let icon_inputs: Vec<Option<String>> =
        rows.iter().map(|r| r.actor.as_ref().and_then(|a| a.icon_url.clone())).collect();
    let resolved_icons = resolve_optional_urls(deps, &icon_inputs).await;

    let notifications = rows
        .into_iter()
        .zip(resolved_icons)
        .map(|(row, icon_url)| NotificationItem {
            notification_id: row.notification_id,
            notification_kind: row.notification_kind,
            detail: row.detail,
            was_read: row.was_read,
            created_at: row.created_at,
            actor: row.actor.map(|mut a| {
                a.icon_url = icon_url;
                a
            }),
            post_id: row.post_id,
            target_post_id: row.target_post_id,
            target_post_preview: row.target_post_preview,
            reply_body: row.reply_body,
            event_id: row.event_id,
            event_title: row.event_title,
        })
        .collect();

    Ok(NotificationListOutcome { notifications, marked_read_count })
}

// === sd06 通報画面 ========================================================================

/// sd06-2〜15: 通報画面に表示する対象の要約を取得する(範囲外・削除済みは 404)。
pub async fn get_report_target(
    deps: &SocialDeps,
    viewer_id: UserId,
    target_type: ReportTargetType,
    target_id: i64,
) -> DomainResult<ReportTargetPreview> {
    if target_id <= 0 {
        return Err(DomainError::Invalid("target_id は 1 以上にしてください".into()));
    }
    if target_type == ReportTargetType::User && target_id == viewer_id.0 {
        return Err(DomainError::Invalid("自分自身は通報できません".into()));
    }
    let viewer = deps.posts.find_viewer(viewer_id).await?.ok_or(DomainError::Unauthorized)?;
    // sd06-3〜14: 対象の種類に応じて対象を取得する
    deps.reports
        .find_target_preview(&viewer, target_type, target_id)
        .await?
        .ok_or(DomainError::NotFound)
}

/// sd06-20〜28: 通報を登録する(理由 1〜7・その他は詳細必須・未対応間の重複は 409・行ロック付き 1 Tx)。
pub async fn create_report(
    deps: &SocialDeps,
    reporter_id: UserId,
    cmd: CreateReportCommand,
) -> DomainResult<CreateReportOutcome> {
    if cmd.target_id <= 0 {
        return Err(DomainError::Invalid("target_id は 1 以上にしてください".into()));
    }
    if cmd.target_type == ReportTargetType::User && cmd.target_id == reporter_id.0 {
        return Err(DomainError::Invalid("自分自身は通報できません".into()));
    }
    // sd06-19: 理由と詳細を確認する(product-specs/通報.md)
    let reason = ReportReason::from_input(cmd.reason)?;
    let detail = validate_report_detail(reason, cmd.detail.as_deref())?;

    let viewer = deps.posts.find_viewer(reporter_id).await?.ok_or(DomainError::Unauthorized)?;
    // 対象が存在し閲覧可能であることを確かめる(範囲外・削除済みは 404)
    deps.reports
        .find_target_preview(&viewer, cmd.target_type, cmd.target_id)
        .await?
        .ok_or(DomainError::NotFound)?;

    let input = CreateReportInput {
        target_type: cmd.target_type,
        target_id: cmd.target_id,
        reason,
        detail,
    };
    let now = deps.clock.now();
    // sd06-21〜26: 行ロック + 未対応重複確認 + reports と対象表の INSERT + 操作ログ(種別 19)(1 Tx: ADR-0086 の形 1)
    let report_id = deps.reports.create_report(reporter_id, &input, now).await?;

    Ok(CreateReportOutcome { report_id, status: "pending" })
}

// === 画像・メディアの一括署名ヘルパー(ADR-0069: 1 件の失敗で一覧を 500 にしない) =========

async fn hydrate_profile(
    deps: &SocialDeps,
    stored: StoredUserProfile,
    post_count: i64,
) -> UserProfileDetail {
    let resolved = resolve_optional_urls(deps, &[stored.icon_url, stored.header_url]).await;
    UserProfileDetail {
        user_id: stored.user_id,
        display_name: stored.display_name,
        user_type: stored.user_type,
        college: stored.college,
        department_name: stored.department_name,
        grade: stored.grade,
        bio: stored.bio,
        icon_url: resolved.first().cloned().flatten(),
        header_url: resolved.get(1).cloned().flatten(),
        post_count,
        following_count: stored.following_count,
        follower_count: stored.follower_count,
    }
}

/// `profiles/...` の保存先パスだけを 1 回の一括署名で URL に変換する。
/// 保存先パスでない値(古い行に残った外部 URL 等)はそのまま返さず `None` に落とし、
/// 署名できなかったパスも `None` に落とす(`validate_profile_image_ref` と同じ理由)。
async fn resolve_optional_urls(
    deps: &SocialDeps,
    inputs: &[Option<String>],
) -> Vec<Option<String>> {
    let mut storage_paths = Vec::new();
    let mut indices = Vec::new();
    for (idx, item) in inputs.iter().enumerate() {
        if let Some(raw) = item.as_deref()
            && is_profile_storage_path(raw)
        {
            indices.push(idx);
            storage_paths.push(raw.to_string());
        }
    }
    let mut result = vec![None; inputs.len()];
    if storage_paths.is_empty() {
        return result;
    }
    let signed = match deps.media_storage.issue_download_urls(&storage_paths).await {
        Ok(urls) if urls.len() == storage_paths.len() => urls,
        _ => vec![None; storage_paths.len()],
    };
    for (slot_idx, url_opt) in indices.into_iter().zip(signed) {
        result[slot_idx] = url_opt;
    }
    result
}

/// 投稿一覧の添付ファイルと投稿者アイコンをまとめて署名する(1 件失敗しても投稿は返す: ADR-0069)。
async fn sign_post_list(
    deps: &SocialDeps,
    viewer_id: UserId,
    stored: Vec<StoredPostItem>,
) -> Vec<PostItem> {
    let mut paths = Vec::new();
    let mut post_media_counts = Vec::with_capacity(stored.len());

    for item in &stored {
        post_media_counts.push(item.media.len());
        for m in &item.media {
            paths.push(m.storage_path.clone());
        }
        if let Some(icon) = item.author.icon_url.as_deref()
            && is_profile_storage_path(icon)
        {
            paths.push(icon.to_string());
        }
    }

    let signed: Vec<Option<String>> = if paths.is_empty() {
        Vec::new()
    } else {
        match deps.media_storage.issue_download_urls(&paths).await {
            Ok(urls) => urls,
            Err(_) => vec![None; paths.len()],
        }
    };

    let mut out = Vec::with_capacity(stored.len());
    let mut cursor = 0usize;
    for (mut item, media_len) in stored.into_iter().zip(post_media_counts) {
        let mut media = Vec::with_capacity(media_len);
        for m in std::mem::take(&mut item.media) {
            let url_opt = signed.get(cursor).cloned().flatten();
            cursor += 1;
            if let Some(url) = url_opt {
                media.push(PostMediaItem { sort_order: m.sort_order, file_kind: m.file_kind, url });
            }
        }
        if item.author.icon_url.as_deref().is_some_and(is_profile_storage_path) {
            let resolved = signed.get(cursor).cloned().flatten();
            cursor += 1;
            item.author.icon_url = resolved;
        } else {
            item.author.icon_url = None;
        }
        out.push(item.into_post_item(viewer_id, media));
    }
    out
}

#[cfg(test)]
mod tests {
    use std::collections::{HashMap, HashSet};
    use std::sync::Mutex;

    use async_trait::async_trait;
    use chrono::{DateTime, TimeZone, Utc};

    use super::*;
    use crate::domain::auto_login_token::RawToken;
    use crate::domain::media::StoredObjectInfo;
    use crate::domain::post::{
        CreatePostInput, DraftItem, LikeToggleOutcome, PostAuthor, PostDeleteTarget, PostFilter,
        PostPoll, PostViewer, PostVisibility, SaveDraftInput, ShareToggleOutcome, StoredPostMedia,
        VisiblePostMeta,
    };
    use crate::domain::report::ReportId;
    use crate::domain::social::{
        FOLLOW_NOTIFICATION_DETAIL, NotificationActor, NotificationId, PostAuthorActionTarget,
        StoredFollowUser, StoredNotificationItem, follow_log_detail, report_log_detail,
    };
    use crate::domain::user_operation_log::UserOperationLogEntry;

    fn fixed_now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 17, 12, 0, 0).single().expect("valid")
    }

    struct FixedClock(DateTime<Utc>);
    impl Clock for FixedClock {
        fn now(&self) -> DateTime<Utc> {
            self.0
        }
    }

    struct FixedTokenGen;
    impl TokenGenerator for FixedTokenGen {
        fn generate(&self) -> DomainResult<RawToken> {
            RawToken::new("a".repeat(64))
        }
    }

    #[derive(Default)]
    struct FakeStore {
        viewers: HashMap<UserId, PostViewer>,
        profiles: HashMap<UserId, StoredUserProfile>,
        posts: HashMap<PostId, StoredPostItem>,
        shared_posts: HashMap<UserId, Vec<PostId>>,
        follows: HashSet<(UserId, UserId)>, // (follower, followee)
        follow_notifications: Vec<(UserId, UserId, String)>,
        user_notifs: HashSet<(UserId, UserId)>, // (setter, target)
        notifications: Vec<StoredNotificationItem>,
        reports: Vec<(UserId, ReportTargetType, i64, i32, Option<String>)>,
        uploaded_files: HashMap<String, StoredObjectInfo>,
        missing_sign_paths: HashSet<String>,
        fail_batch_signing: bool,
        logs: Vec<(UserId, UserOperation, Option<String>)>,
    }

    struct FakeRepos(Arc<Mutex<FakeStore>>);

    #[async_trait]
    impl PostRepo for FakeRepos {
        async fn find_viewer(&self, user_id: UserId) -> DomainResult<Option<PostViewer>> {
            Ok(self.0.lock().expect("lock").viewers.get(&user_id).cloned())
        }
        async fn list_timeline(
            &self,
            _viewer: &PostViewer,
            _filter: &PostFilter,
            _limit: i64,
            _offset: i64,
        ) -> DomainResult<Vec<StoredPostItem>> {
            Ok(Vec::new())
        }
        async fn list_following_timeline(
            &self,
            _viewer: &PostViewer,
            _followee_ids: &[UserId],
            _filter: &PostFilter,
            _limit: i64,
            _offset: i64,
        ) -> DomainResult<Vec<StoredPostItem>> {
            Ok(Vec::new())
        }
        async fn count_timeline(
            &self,
            _viewer: &PostViewer,
            _followee_ids: Option<&[UserId]>,
            _filter: &PostFilter,
        ) -> DomainResult<i64> {
            Ok(0)
        }
        async fn list_drafts(&self, _author_id: UserId) -> DomainResult<Vec<DraftItem>> {
            Ok(Vec::new())
        }
        async fn save_draft(
            &self,
            _author_id: UserId,
            _input: &SaveDraftInput,
            _now: DateTime<Utc>,
        ) -> DomainResult<Option<DraftItem>> {
            Ok(None)
        }
        async fn publish_new_post(
            &self,
            _author_id: UserId,
            _input: &CreatePostInput,
            _now: DateTime<Utc>,
        ) -> DomainResult<PostId> {
            Ok(PostId(1))
        }
        async fn publish_draft_post(
            &self,
            _author_id: UserId,
            _draft_id: PostId,
            _input: &CreatePostInput,
            _now: DateTime<Utc>,
        ) -> DomainResult<Option<PostId>> {
            Ok(None)
        }
        async fn find_visible_post(
            &self,
            post_id: PostId,
            _viewer: &PostViewer,
        ) -> DomainResult<Option<StoredPostItem>> {
            Ok(self.0.lock().expect("lock").posts.get(&post_id).cloned())
        }
        async fn list_visible_comments(
            &self,
            _parent_post_id: PostId,
            _viewer: &PostViewer,
        ) -> DomainResult<Vec<StoredPostItem>> {
            Ok(Vec::new())
        }
        async fn find_visible_post_meta(
            &self,
            _post_id: PostId,
            _viewer: &PostViewer,
        ) -> DomainResult<Option<VisiblePostMeta>> {
            Ok(None)
        }
        async fn create_comment(
            &self,
            _author_id: UserId,
            _parent: &VisiblePostMeta,
            _body: &str,
            _now: DateTime<Utc>,
        ) -> DomainResult<PostId> {
            Ok(PostId(1))
        }
        async fn toggle_like(
            &self,
            _user_id: UserId,
            post_id: PostId,
            _now: DateTime<Utc>,
        ) -> DomainResult<LikeToggleOutcome> {
            Ok(LikeToggleOutcome { post_id, liked: true, like_count: 1 })
        }
        async fn toggle_share(
            &self,
            _user_id: UserId,
            post_id: PostId,
            _now: DateTime<Utc>,
        ) -> DomainResult<ShareToggleOutcome> {
            Ok(ShareToggleOutcome { post_id, shared: true, share_count: 1 })
        }
        async fn has_poll_option(&self, _post_id: PostId, _sort_order: i32) -> DomainResult<bool> {
            Ok(false)
        }
        async fn vote_poll(
            &self,
            _user_id: UserId,
            _post_id: PostId,
            _sort_order: i32,
            _now: DateTime<Utc>,
        ) -> DomainResult<(bool, PostPoll)> {
            Ok((false, PostPoll { options: vec![], total_votes: 0, my_vote: None }))
        }
        async fn find_post_for_delete(
            &self,
            _post_id: PostId,
        ) -> DomainResult<Option<PostDeleteTarget>> {
            Ok(None)
        }
        async fn soft_delete_post(
            &self,
            _post_id: PostId,
            _caller: crate::domain::auto_login_token::Principal,
            _deleted_at: DateTime<Utc>,
        ) -> DomainResult<bool> {
            Ok(false)
        }
    }

    #[async_trait]
    impl SocialProfileRepo for FakeRepos {
        async fn find_active_profile(
            &self,
            user_id: UserId,
        ) -> DomainResult<Option<StoredUserProfile>> {
            Ok(self.0.lock().expect("lock").profiles.get(&user_id).cloned())
        }

        async fn list_author_posts(
            &self,
            author_id: UserId,
            viewer: &PostViewer,
            _limit: i64,
            _offset: i64,
        ) -> DomainResult<Vec<StoredPostItem>> {
            let s = self.0.lock().expect("lock");
            let mut items: Vec<StoredPostItem> = s
                .posts
                .values()
                .filter(|p| {
                    p.author.user_id == author_id
                        && p.reply_to_id.is_none()
                        && viewer.can_view(
                            p.author.user_id,
                            p.visibility,
                            &p.visibility_department_ids,
                            None,
                        )
                })
                .cloned()
                .collect();
            items.sort_by(|a, b| b.is_pinned.cmp(&a.is_pinned).then(b.posted_at.cmp(&a.posted_at)));
            Ok(items)
        }

        async fn count_author_posts(
            &self,
            author_id: UserId,
            viewer: &PostViewer,
        ) -> DomainResult<i64> {
            Ok(self.list_author_posts(author_id, viewer, 100, 0).await?.len() as i64)
        }

        async fn list_shared_posts(
            &self,
            user_id: UserId,
            _viewer: &PostViewer,
            _limit: i64,
            _offset: i64,
        ) -> DomainResult<Vec<StoredPostItem>> {
            let s = self.0.lock().expect("lock");
            let ids = s.shared_posts.get(&user_id).cloned().unwrap_or_default();
            Ok(ids.into_iter().filter_map(|id| s.posts.get(&id).cloned()).collect())
        }

        async fn find_post_for_author_action(
            &self,
            post_id: PostId,
            viewer: &PostViewer,
        ) -> DomainResult<Option<PostAuthorActionTarget>> {
            let s = self.0.lock().expect("lock");
            Ok(s.posts
                .get(&post_id)
                .filter(|p| {
                    viewer.can_view(
                        p.author.user_id,
                        p.visibility,
                        &p.visibility_department_ids,
                        None,
                    )
                })
                .map(|p| PostAuthorActionTarget {
                    post_id: p.post_id,
                    author_id: p.author.user_id,
                    reply_to_id: p.reply_to_id,
                    is_pinned: p.is_pinned,
                }))
        }

        async fn update_post_body(
            &self,
            post_id: PostId,
            body: &str,
            updated_at: DateTime<Utc>,
        ) -> DomainResult<bool> {
            let mut s = self.0.lock().expect("lock");
            if let Some(p) = s.posts.get_mut(&post_id) {
                p.body = body.to_string();
                p.updated_at = Some(updated_at);
                return Ok(true);
            }
            Ok(false)
        }

        async fn toggle_post_pin(&self, post_id: PostId) -> DomainResult<Option<bool>> {
            let mut s = self.0.lock().expect("lock");
            if let Some(p) = s.posts.get_mut(&post_id) {
                p.is_pinned = !p.is_pinned;
                return Ok(Some(p.is_pinned));
            }
            Ok(None)
        }

        async fn update_profile(
            &self,
            user_id: UserId,
            input: &UpdateProfileInput,
        ) -> DomainResult<bool> {
            let mut s = self.0.lock().expect("lock");
            if let Some(pr) = s.profiles.get_mut(&user_id) {
                pr.display_name = input.display_name.clone();
                pr.grade = input.grade;
                pr.bio = input.bio.clone();
                pr.icon_url = input.icon_url.clone();
                pr.header_url = input.header_url.clone();
                return Ok(true);
            }
            Ok(false)
        }
    }

    #[async_trait]
    impl FollowRepo for FakeRepos {
        async fn list_follows(
            &self,
            target_user_id: UserId,
            viewer_id: UserId,
            tab: FollowTab,
            filter: &FollowFilter,
            _limit: i64,
            _offset: i64,
        ) -> DomainResult<Vec<StoredFollowUser>> {
            let s = self.0.lock().expect("lock");
            let ids: Vec<UserId> = match tab {
                FollowTab::Following => s
                    .follows
                    .iter()
                    .filter(|(f, _)| *f == target_user_id)
                    .map(|(_, t)| *t)
                    .collect(),
                FollowTab::Followers => s
                    .follows
                    .iter()
                    .filter(|(_, t)| *t == target_user_id)
                    .map(|(f, _)| *f)
                    .collect(),
            };
            let mut out = Vec::new();
            for id in ids {
                let Some(pr) = s.profiles.get(&id) else {
                    continue;
                };
                if let Some(q) = filter.query.as_deref()
                    && !pr.display_name.contains(q)
                {
                    continue;
                }
                if let Some(c) = filter.college.as_deref()
                    && pr.college.as_deref() != Some(c)
                {
                    continue;
                }
                if let Some(g) = filter.grade
                    && pr.grade != Some(g)
                {
                    continue;
                }
                out.push(StoredFollowUser {
                    user_id: pr.user_id,
                    display_name: pr.display_name.clone(),
                    user_type: pr.user_type,
                    college: pr.college.clone(),
                    department_name: pr.department_name.clone(),
                    grade: pr.grade,
                    icon_url: pr.icon_url.clone(),
                    is_following: s.follows.contains(&(viewer_id, pr.user_id)),
                    is_followed_by: s.follows.contains(&(pr.user_id, viewer_id)),
                });
            }
            Ok(out)
        }

        async fn find_relationship(
            &self,
            viewer_id: UserId,
            target_user_id: UserId,
        ) -> DomainResult<(bool, bool)> {
            let s = self.0.lock().expect("lock");
            Ok((
                s.follows.contains(&(viewer_id, target_user_id)),
                s.follows.contains(&(target_user_id, viewer_id)),
            ))
        }

        async fn toggle_follow(
            &self,
            follower_id: UserId,
            followee_id: UserId,
            _now: DateTime<Utc>,
        ) -> DomainResult<FollowToggleOutcome> {
            let mut s = self.0.lock().expect("lock");
            let following = if s.follows.remove(&(follower_id, followee_id)) {
                if let Some(me) = s.profiles.get_mut(&follower_id) {
                    me.following_count = (me.following_count - 1).max(0);
                }
                if let Some(other) = s.profiles.get_mut(&followee_id) {
                    other.follower_count = (other.follower_count - 1).max(0);
                }
                false
            } else {
                s.follows.insert((follower_id, followee_id));
                if let Some(me) = s.profiles.get_mut(&follower_id) {
                    me.following_count += 1;
                }
                if let Some(other) = s.profiles.get_mut(&followee_id) {
                    other.follower_count += 1;
                }
                true
            };
            let follower_count =
                s.profiles.get(&followee_id).map(|p| p.follower_count).unwrap_or(0);
            // 実装と同じく、通知と操作ログも同じ呼び出しの中で書く(ADR-0086 の形 1)
            if following {
                s.follow_notifications.push((
                    followee_id,
                    follower_id,
                    FOLLOW_NOTIFICATION_DETAIL.to_string(),
                ));
            }
            s.logs.push((
                follower_id,
                UserOperation::ToggleFollow,
                Some(follow_log_detail(following, followee_id)),
            ));
            Ok(FollowToggleOutcome { user_id: followee_id, following, follower_count })
        }
    }

    #[async_trait]
    impl UserNotificationSettingRepo for FakeRepos {
        async fn is_enabled(
            &self,
            setter_id: UserId,
            target_user_id: UserId,
        ) -> DomainResult<bool> {
            Ok(self.0.lock().expect("lock").user_notifs.contains(&(setter_id, target_user_id)))
        }

        async fn toggle(
            &self,
            setter_id: UserId,
            target_user_id: UserId,
            _now: DateTime<Utc>,
        ) -> DomainResult<bool> {
            let mut s = self.0.lock().expect("lock");
            if s.user_notifs.remove(&(setter_id, target_user_id)) {
                Ok(false)
            } else {
                s.user_notifs.insert((setter_id, target_user_id));
                Ok(true)
            }
        }
    }

    #[async_trait]
    impl NotificationRepo for FakeRepos {
        async fn list_and_mark_read(
            &self,
            _user_id: UserId,
            filter: NotificationFilter,
            _limit: i64,
            _offset: i64,
        ) -> DomainResult<(Vec<StoredNotificationItem>, u64)> {
            let mut s = self.0.lock().expect("lock");
            let mut marked = 0u64;
            let mut out = Vec::new();
            for n in &mut s.notifications {
                let matches = match filter {
                    NotificationFilter::All => true,
                    NotificationFilter::Posts => matches!(n.notification_kind, 1..=5),
                    NotificationFilter::Events => {
                        matches!(n.notification_kind, 5..=8 | 10..=12) && n.event_id.is_some()
                    }
                };
                if !matches {
                    continue;
                }
                out.push(n.clone());
                if !n.was_read {
                    n.was_read = true;
                    marked += 1;
                }
            }
            Ok((out, marked))
        }
    }

    #[async_trait]
    impl ReportRepo for FakeRepos {
        async fn find_target_preview(
            &self,
            viewer: &PostViewer,
            target_type: ReportTargetType,
            target_id: i64,
        ) -> DomainResult<Option<ReportTargetPreview>> {
            let s = self.0.lock().expect("lock");
            let already = s.reports.iter().any(|(r, t, id, _, _)| {
                *r == viewer.user_id && *t == target_type && *id == target_id
            });
            match target_type {
                ReportTargetType::Post => {
                    let Some(p) = s.posts.get(&PostId(target_id)) else {
                        return Ok(None);
                    };
                    if !viewer.can_view(
                        p.author.user_id,
                        p.visibility,
                        &p.visibility_department_ids,
                        None,
                    ) {
                        return Ok(None);
                    }
                    Ok(Some(ReportTargetPreview {
                        target_type,
                        target_id,
                        display_name: p.author.display_name.clone(),
                        user_type: Some(p.author.user_type),
                        summary: p.body.clone(),
                        occurred_at: Some(p.posted_at),
                        already_reported: already,
                    }))
                }
                ReportTargetType::User => {
                    let Some(pr) = s.profiles.get(&UserId(target_id)) else {
                        return Ok(None);
                    };
                    Ok(Some(ReportTargetPreview {
                        target_type,
                        target_id,
                        display_name: pr.display_name.clone(),
                        user_type: Some(pr.user_type),
                        summary: pr.department_name.clone().unwrap_or_default(),
                        occurred_at: None,
                        already_reported: already,
                    }))
                }
                _ => Ok(None),
            }
        }

        async fn create_report(
            &self,
            reporter_id: UserId,
            input: &CreateReportInput,
            _reported_at: DateTime<Utc>,
        ) -> DomainResult<ReportId> {
            let mut s = self.0.lock().expect("lock");
            if s.reports.iter().any(|(r, t, id, _, _)| {
                *r == reporter_id && *t == input.target_type && *id == input.target_id
            }) {
                return Err(DomainError::Conflict("すでに通報済みです".into()));
            }
            let next_id = ReportId((s.reports.len() + 1) as i64);
            s.reports.push((
                reporter_id,
                input.target_type,
                input.target_id,
                input.reason.code(),
                input.detail.clone(),
            ));
            // 実装と同じく、操作ログも同じ呼び出しの中で書く(ADR-0086 の形 1)
            s.logs.push((
                reporter_id,
                UserOperation::CreateReport,
                Some(report_log_detail(next_id, input)),
            ));
            Ok(next_id)
        }
    }

    #[async_trait]
    impl MediaStorage for FakeRepos {
        async fn issue_upload_url(
            &self,
            storage_path: &str,
            content_type: &str,
            _max_bytes: u64,
        ) -> DomainResult<IssuedUploadUrl> {
            Ok(IssuedUploadUrl {
                upload_url: format!("/dev/media/upload/{storage_path}"),
                storage_path: storage_path.to_string(),
                method: "PUT".into(),
                content_type: content_type.to_string(),
                expires_in_secs: 300,
            })
        }

        async fn issue_download_urls(
            &self,
            storage_paths: &[String],
        ) -> DomainResult<Vec<Option<String>>> {
            let s = self.0.lock().expect("lock");
            if s.fail_batch_signing {
                return Err(DomainError::Internal("storage down".into()));
            }
            Ok(storage_paths
                .iter()
                .map(|p| {
                    if s.missing_sign_paths.contains(p) {
                        None
                    } else {
                        Some(format!("https://signed.example/{p}"))
                    }
                })
                .collect())
        }

        async fn stat(&self, storage_path: &str) -> DomainResult<Option<StoredObjectInfo>> {
            Ok(self.0.lock().expect("lock").uploaded_files.get(storage_path).cloned())
        }
    }

    #[async_trait]
    impl UserOperationLogRepo for FakeRepos {
        async fn record(
            &self,
            user_id: UserId,
            operation: UserOperation,
            detail: Option<&str>,
            _logged_at: DateTime<Utc>,
        ) -> DomainResult<()> {
            self.0.lock().expect("lock").logs.push((user_id, operation, detail.map(String::from)));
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

    fn seed_deps() -> (Arc<Mutex<FakeStore>>, SocialDeps) {
        let store = Arc::new(Mutex::new(FakeStore::default()));
        {
            let mut s = store.lock().expect("lock");
            let u1 = UserId(1);
            let u2 = UserId(2);
            let staff = UserId(3);
            s.viewers.insert(
                u1,
                PostViewer {
                    user_id: u1,
                    user_type: UserType::Student,
                    department_id: Some(crate::domain::department::DepartmentId(1)),
                },
            );
            s.viewers.insert(
                u2,
                PostViewer {
                    user_id: u2,
                    user_type: UserType::Student,
                    department_id: Some(crate::domain::department::DepartmentId(2)),
                },
            );
            s.viewers.insert(
                staff,
                PostViewer { user_id: staff, user_type: UserType::Staff, department_id: None },
            );
            s.profiles.insert(
                u1,
                StoredUserProfile {
                    user_id: u1,
                    display_name: "田中 太郎".into(),
                    user_type: UserType::Student,
                    college: Some("ITカレッジ".into()),
                    department_name: Some("AIシステム科".into()),
                    grade: Some(2),
                    bio: Some("よろしく".into()),
                    icon_url: Some("profiles/1/icon.png".into()),
                    header_url: None,
                    following_count: 0,
                    follower_count: 0,
                },
            );
            s.profiles.insert(
                u2,
                StoredUserProfile {
                    user_id: u2,
                    display_name: "山田 花子".into(),
                    user_type: UserType::Student,
                    college: Some("デザインカレッジ".into()),
                    department_name: Some("グラフィックデザイン科".into()),
                    grade: Some(1),
                    bio: None,
                    icon_url: Some("https://example.com/u2.png".into()),
                    header_url: None,
                    following_count: 0,
                    follower_count: 0,
                },
            );
            s.profiles.insert(
                staff,
                StoredUserProfile {
                    user_id: staff,
                    display_name: "佐々木 誠".into(),
                    user_type: UserType::Staff,
                    college: None,
                    department_name: None,
                    grade: None,
                    bio: None,
                    icon_url: None,
                    header_url: None,
                    following_count: 0,
                    follower_count: 0,
                },
            );
            s.posts.insert(
                PostId(10),
                StoredPostItem {
                    post_id: PostId(10),
                    reply_to_id: None,
                    author: PostAuthor {
                        user_id: u1,
                        display_name: "田中 太郎".into(),
                        user_type: UserType::Student,
                        college: Some("ITカレッジ".into()),
                        department_name: Some("AIシステム科".into()),
                        grade: Some(2),
                        icon_url: Some("profiles/1/icon.png".into()),
                    },
                    body: "最初の投稿".into(),
                    place: None,
                    visibility: PostVisibility::WholeCampus,
                    visibility_department_ids: vec![],
                    posted_at: fixed_now(),
                    updated_at: None,
                    is_pinned: false,
                    like_count: 0,
                    share_count: 0,
                    comment_count: 0,
                    liked_by_me: false,
                    shared_by_me: false,
                    shared_by_display_name: None,
                    media: vec![StoredPostMedia {
                        sort_order: 1,
                        file_kind: MediaKind::Photo,
                        storage_path: "posts/1/a.jpg".into(),
                    }],
                    poll: None,
                },
            );
            s.posts.insert(
                PostId(11),
                StoredPostItem {
                    post_id: PostId(11),
                    reply_to_id: Some(PostId(10)),
                    author: PostAuthor {
                        user_id: u1,
                        display_name: "田中 太郎".into(),
                        user_type: UserType::Student,
                        college: Some("ITカレッジ".into()),
                        department_name: Some("AIシステム科".into()),
                        grade: Some(2),
                        icon_url: None,
                    },
                    body: "自分のコメント".into(),
                    place: None,
                    visibility: PostVisibility::WholeCampus,
                    visibility_department_ids: vec![],
                    posted_at: fixed_now(),
                    updated_at: None,
                    is_pinned: false,
                    like_count: 0,
                    share_count: 0,
                    comment_count: 0,
                    liked_by_me: false,
                    shared_by_me: false,
                    shared_by_display_name: None,
                    media: vec![],
                    poll: None,
                },
            );
        }
        let repos = Arc::new(FakeRepos(store.clone()));
        let deps = SocialDeps {
            posts: repos.clone(),
            profiles: repos.clone(),
            follows: repos.clone(),
            user_notifications: repos.clone(),
            notifications: repos.clone(),
            reports: repos.clone(),
            media_storage: repos.clone(),
            token_generator: Arc::new(FixedTokenGen),
            user_operation_logs: repos,
            clock: Arc::new(FixedClock(fixed_now())),
        };
        (store, deps)
    }

    #[tokio::test]
    async fn sd19_自分のプロフィール取得と投稿編集と固定切り替えができる() {
        let (store, deps) = seed_deps();
        let own = get_own_profile(&deps, UserId(1), None, None).await.expect("own profile");
        assert_eq!(own.profile.display_name, "田中 太郎");
        assert_eq!(
            own.profile.icon_url.as_deref(),
            Some("https://signed.example/profiles/1/icon.png")
        );
        assert_eq!(own.profile.post_count, 1);
        assert_eq!(own.posts.len(), 1);
        assert!(!own.posts[0].is_edited);

        // 投稿編集: updated_at が入り is_edited=true、操作ログ 15 を記録
        let edited = edit_post(&deps, UserId(1), PostId(10), "  直した本文  ").await.expect("edit");
        assert_eq!(edited.body, "直した本文");
        assert!(edited.is_edited);
        assert!(edited.updated_at.is_some());

        // 他人の投稿は編集も固定も 403
        assert!(matches!(
            edit_post(&deps, UserId(2), PostId(10), "乗っ取り").await,
            Err(DomainError::Forbidden)
        ));
        assert!(matches!(
            toggle_pin_post(&deps, UserId(2), PostId(10)).await,
            Err(DomainError::Forbidden)
        ));

        // コメントの固定は 400
        assert!(matches!(
            toggle_pin_post(&deps, UserId(1), PostId(11)).await,
            Err(DomainError::Invalid(_))
        ));

        // 固定切り替え(updated_at を変えない)
        let pin1 = toggle_pin_post(&deps, UserId(1), PostId(10)).await.expect("pin");
        assert!(pin1.is_pinned);
        let pin2 = toggle_pin_post(&deps, UserId(1), PostId(10)).await.expect("unpin");
        assert!(!pin2.is_pinned);

        let logs = &store.lock().expect("lock").logs;
        assert!(logs.iter().any(|(u, op, d)| *u == UserId(1)
            && *op == UserOperation::EditPost
            && d.as_deref() == Some("post_id=10")));
    }

    #[tokio::test]
    async fn sd20_プロフィール編集はアップロード検証と教職員学年拒否を守る() {
        let (store, deps) = seed_deps();
        let editable = get_editable_profile(&deps, UserId(1)).await.expect("editable");
        assert_eq!(editable.available_grades, vec![1, 2, 3, 4]);
        assert_eq!(editable.icon_storage_path.as_deref(), Some("profiles/1/icon.png"));

        // アップロード URL 発行
        let upload = issue_profile_image_upload_url(
            &deps,
            UserId(1),
            &UploadFileSpec { content_type: "image/png".into(), size_bytes: 2048 },
        )
        .await
        .expect("upload url");
        assert!(upload.storage_path.starts_with("profiles/1/"));

        // 未アップロードのパスで更新しようとすると 400
        let err = update_profile(
            &deps,
            UserId(1),
            UpdateProfileCommand {
                display_name: "田中 次郎".into(),
                grade: Some(3),
                bio: Some("更新後の自己紹介".into()),
                icon_url: Some(upload.storage_path.clone()),
                header_url: None,
            },
        )
        .await;
        assert!(matches!(err, Err(DomainError::Invalid(_))));

        // ファイルを置いた後は更新でき、操作ログ 16 が残る
        store.lock().expect("lock").uploaded_files.insert(
            upload.storage_path.clone(),
            StoredObjectInfo { size_bytes: 2048, content_type: Some("image/png".into()) },
        );
        // 外の URL は画像として受け付けない(ADR-0069 の確認を通らないため。レビュー対応)
        let external = update_profile(
            &deps,
            UserId(1),
            UpdateProfileCommand {
                display_name: "田中 次郎".into(),
                grade: Some(3),
                bio: Some("更新後の自己紹介".into()),
                icon_url: Some(upload.storage_path.clone()),
                header_url: Some("https://example.com/header.jpg".into()),
            },
        )
        .await;
        assert!(matches!(external, Err(DomainError::Invalid(_))));
        let updated = update_profile(
            &deps,
            UserId(1),
            UpdateProfileCommand {
                display_name: "田中 次郎".into(),
                grade: Some(3),
                bio: Some("更新後の自己紹介".into()),
                icon_url: Some(upload.storage_path.clone()),
                header_url: None,
            },
        )
        .await
        .expect("updated");
        assert_eq!(updated.display_name, "田中 次郎");
        assert_eq!(updated.grade, Some(3));
        assert_eq!(updated.header_url, None);

        // 教職員は学年を設定できない
        let staff_err = update_profile(
            &deps,
            UserId(3),
            UpdateProfileCommand {
                display_name: "佐々木 誠".into(),
                grade: Some(1),
                bio: None,
                icon_url: None,
                header_url: None,
            },
        )
        .await;
        assert!(matches!(staff_err, Err(DomainError::Invalid(_))));
    }

    #[tokio::test]
    async fn sd21_sd22_フォロー切り替えと相手別通知とプロフィール閲覧ができる() {
        let (store, deps) = seed_deps();
        // 自分自身はフォローも相手別通知も 400
        assert!(matches!(
            toggle_follow(&deps, UserId(1), UserId(1)).await,
            Err(DomainError::Invalid(_))
        ));
        assert!(matches!(
            toggle_user_notification(&deps, UserId(1), UserId(1)).await,
            Err(DomainError::Invalid(_))
        ));

        // フォロー登録: 件数 +1、フォロー通知、操作ログ 17
        let f1 = toggle_follow(&deps, UserId(1), UserId(2)).await.expect("follow");
        assert!(f1.following);
        assert_eq!(f1.follower_count, 1);
        assert_eq!(store.lock().expect("lock").follow_notifications.len(), 1);

        // 相手別通知オン → オフ(操作ログ 18)
        let n1 = toggle_user_notification(&deps, UserId(1), UserId(2)).await.expect("bell on");
        assert!(n1.notify_enabled);

        // ユーザープロフィール確認
        let other = get_user_profile(&deps, UserId(1), UserId(2), None, None).await.expect("other");
        assert!(other.is_following);
        assert!(!other.is_followed_by);
        assert!(other.notify_enabled);

        // フォロー一覧(相互フォロー判定含む)
        let _ = toggle_follow(&deps, UserId(2), UserId(1)).await.expect("follow back");
        let list = list_follows(
            &deps,
            UserId(1),
            UserId(1),
            FollowTab::Followers,
            FollowFilter::default(),
            None,
            None,
        )
        .await
        .expect("followers");
        assert_eq!(list.users.len(), 1);
        assert!(list.users[0].is_mutual);

        // フォロー解除: 件数 -1、追加通知なし
        let f2 = toggle_follow(&deps, UserId(1), UserId(2)).await.expect("unfollow");
        assert!(!f2.following);
        assert_eq!(f2.follower_count, 0);
        // sd21-38〜39: 解除では通知しない(登録 2 回分だけ)
        assert_eq!(store.lock().expect("lock").follow_notifications.len(), 2);
        // 削除済み・停止中(プロフィールが取れない)相手は 404
        assert!(matches!(
            toggle_follow(&deps, UserId(1), UserId(999)).await,
            Err(DomainError::NotFound)
        ));
        assert!(matches!(
            toggle_user_notification(&deps, UserId(1), UserId(999)).await,
            Err(DomainError::NotFound)
        ));
        assert!(matches!(
            get_user_profile(&deps, UserId(1), UserId(999), None, None).await,
            Err(DomainError::NotFound)
        ));
        let n2 = toggle_user_notification(&deps, UserId(1), UserId(2)).await.expect("bell off");
        assert!(!n2.notify_enabled);
    }

    #[tokio::test]
    async fn sd16_通知一覧は取得前既読状態を返しつつ未読を既読化する() {
        let (store, deps) = seed_deps();
        store.lock().expect("lock").notifications.push(StoredNotificationItem {
            notification_id: NotificationId(1),
            notification_kind: 3,
            detail: "コメント: こんにちは".into(),
            was_read: false,
            created_at: fixed_now(),
            actor: Some(NotificationActor {
                user_id: UserId(2),
                display_name: "山田 花子".into(),
                user_type: UserType::Student,
                icon_url: Some("profiles/2/missing.png".into()),
            }),
            post_id: Some(PostId(11)),
            target_post_id: Some(PostId(10)),
            target_post_preview: Some("最初の投稿".into()),
            reply_body: Some("こんにちは".into()),
            event_id: None,
            event_title: None,
        });
        // 1 件だけ署名できないアイコンがあっても 500 にせず None にして返す(ADR-0069)
        store.lock().expect("lock").missing_sign_paths.insert("profiles/2/missing.png".into());

        let first = list_notifications(&deps, UserId(1), NotificationFilter::All, None, None)
            .await
            .expect("first fetch");
        assert_eq!(first.notifications.len(), 1);
        assert!(!first.notifications[0].was_read);
        assert_eq!(first.marked_read_count, 1);
        assert_eq!(first.notifications[0].actor.as_ref().expect("actor").icon_url, None);

        let second = list_notifications(&deps, UserId(1), NotificationFilter::All, None, None)
            .await
            .expect("second fetch");
        assert!(second.notifications[0].was_read);
        assert_eq!(second.marked_read_count, 0);
    }

    #[tokio::test]
    async fn sd06_通報は理由と詳細と重複を検証し操作ログを残す() {
        let (store, deps) = seed_deps();
        // 自分自身の通報は 400
        assert!(matches!(
            get_report_target(&deps, UserId(1), ReportTargetType::User, 1).await,
            Err(DomainError::Invalid(_))
        ));
        assert!(matches!(
            create_report(
                &deps,
                UserId(1),
                CreateReportCommand {
                    target_type: ReportTargetType::User,
                    target_id: 1,
                    reason: 1,
                    detail: None,
                }
            )
            .await,
            Err(DomainError::Invalid(_))
        ));

        // その他で詳細なしは 400
        assert!(matches!(
            create_report(
                &deps,
                UserId(1),
                CreateReportCommand {
                    target_type: ReportTargetType::Post,
                    target_id: 10,
                    reason: 7,
                    detail: Some("  \u{3000} ".into()),
                }
            )
            .await,
            Err(DomainError::Invalid(_))
        ));

        // 正常登録
        let created = create_report(
            &deps,
            UserId(1),
            CreateReportCommand {
                target_type: ReportTargetType::Post,
                target_id: 10,
                reason: 7,
                detail: Some("規約に反する内容です".into()),
            },
        )
        .await
        .expect("report created");
        assert_eq!(created.report_id, ReportId(1));
        assert_eq!(created.status, "pending");

        // 未対応間の重複通報は 409
        let dup = create_report(
            &deps,
            UserId(1),
            CreateReportCommand {
                target_type: ReportTargetType::Post,
                target_id: 10,
                reason: 6,
                detail: None,
            },
        )
        .await;
        assert!(matches!(dup, Err(DomainError::Conflict(_))));

        // 操作ログ 19 が記録されている
        assert!(
            store
                .lock()
                .expect("lock")
                .logs
                .iter()
                .any(|(_, op, _)| *op == UserOperation::CreateReport)
        );
    }

    #[tokio::test]
    async fn ストレージの一括署名が失敗してもプロフィール一覧と投稿一覧を500にしない() {
        let (store, deps) = seed_deps();
        store.lock().expect("lock").fail_batch_signing = true;

        let own = get_own_profile(&deps, UserId(1), None, None).await.expect("degrade ok");
        assert_eq!(own.profile.icon_url, None);
        assert_eq!(own.posts.len(), 1);
        assert!(own.posts[0].media.is_empty());
        assert_eq!(own.posts[0].author.icon_url, None);
    }

    #[tokio::test]
    async fn profiles配下以外の画像値はプロフィール・一覧・通知・投稿でnoneにする() {
        let (store, deps) = seed_deps();
        {
            let mut s = store.lock().expect("lock");
            // u2 には既定で https://example.com/u2.png が入っている。ヘッダーにも外部 URL を設定する
            if let Some(p2) = s.profiles.get_mut(&UserId(2)) {
                p2.header_url = Some("https://example.com/u2-header.png".into());
            }
            if let Some(post) = s.posts.get_mut(&PostId(10)) {
                post.author.icon_url = Some("https://example.com/post-author.png".into());
            }
            s.follows.insert((UserId(1), UserId(2)));
            s.notifications.push(StoredNotificationItem {
                notification_id: NotificationId(99),
                notification_kind: 1,
                detail: "いいね".into(),
                was_read: false,
                created_at: fixed_now(),
                actor: Some(NotificationActor {
                    user_id: UserId(2),
                    display_name: "山田 花子".into(),
                    user_type: UserType::Student,
                    icon_url: Some("https://example.com/actor.png".into()),
                }),
                post_id: Some(PostId(10)),
                target_post_id: Some(PostId(10)),
                target_post_preview: Some("最初の投稿".into()),
                reply_body: None,
                event_id: None,
                event_title: None,
            });
        }

        // 他人プロフィール(sd22)
        let other = get_user_profile(&deps, UserId(1), UserId(2), None, None).await.expect("other");
        assert_eq!(other.profile.icon_url, None);
        assert_eq!(other.profile.header_url, None);

        // プロフィール編集(sd20)
        let editable = get_editable_profile(&deps, UserId(2)).await.expect("editable");
        assert_eq!(editable.icon_url, None);
        assert_eq!(editable.header_url, None);

        // フォロー一覧(sd21)
        let follows = list_follows(
            &deps,
            UserId(1),
            UserId(1),
            FollowTab::Following,
            FollowFilter::default(),
            None,
            None,
        )
        .await
        .expect("follows");
        assert_eq!(follows.users.len(), 1);
        assert_eq!(follows.users[0].icon_url, None);

        // 通知一覧(sd16)
        let notifs = list_notifications(&deps, UserId(1), NotificationFilter::All, None, None)
            .await
            .expect("notifs");
        assert_eq!(notifs.notifications[0].actor.as_ref().expect("actor").icon_url, None);

        // プロフィールの投稿一覧(sd19: sign_post_list)
        let own = get_own_profile(&deps, UserId(1), None, None).await.expect("own");
        assert_eq!(own.posts[0].author.icon_url, None);
    }
}
