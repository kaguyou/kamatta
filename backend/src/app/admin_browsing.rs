//! sd27 検索画面（管理者）ctl・sd28 タイムライン画面（管理者）ctl のユースケース。
//! 管理者は公開範囲の制限(選んだ学科だけ)を含め削除済み・下書き以外の全投稿を閲覧できる。
//! 投稿の削除(sd28 の ref 投稿の削除)は既存の sd41(`DELETE /posts/{post_id}`)を再利用する。
use std::sync::Arc;

use crate::domain::admin_browsing::{
    AdminBrowsingRepo, AdminPostDetailOutcome, AdminPostItem, AdminSearchUserItem,
    AdminTimelineOutcome, StoredAdminPostItem, validate_search_keyword,
};
use crate::domain::error::{DomainError, DomainResult};
use crate::domain::media::MediaStorage;
use crate::domain::post::{PostId, PostMediaItem, normalize_limit_offset};

/// sd27・sd28 が使う外部依存。
#[derive(Clone)]
pub struct AdminBrowsingDeps {
    pub browsing: Arc<dyn AdminBrowsingRepo>,
    pub media_storage: Arc<dyn MediaStorage>,
}

/// sd27-4〜7: ユーザーをキーワードで検索する(削除済みは除外、停止中は含む)。
pub async fn search_users(
    deps: &AdminBrowsingDeps,
    raw_keyword: &str,
    limit: Option<i64>,
    offset: Option<i64>,
) -> DomainResult<Vec<AdminSearchUserItem>> {
    let keyword = validate_search_keyword(raw_keyword)?;
    let (limit, offset) = normalize_limit_offset(limit, offset)?;
    deps.browsing.search_users(&keyword, limit, offset).await
}

/// sd27-4・8〜10: 投稿をキーワードで検索する(公開範囲制限なし、削除済み・下書きは除外)。
pub async fn search_posts(
    deps: &AdminBrowsingDeps,
    raw_keyword: &str,
    limit: Option<i64>,
    offset: Option<i64>,
) -> DomainResult<Vec<AdminPostItem>> {
    let keyword = validate_search_keyword(raw_keyword)?;
    let (limit, offset) = normalize_limit_offset(limit, offset)?;
    let stored = deps.browsing.search_posts(&keyword, limit, offset).await?;
    sign_admin_posts(deps, stored).await
}

/// sd28-2〜5: すべての投稿(削除済み・下書きを除く)を新しい順にページング取得する。
pub async fn list_timeline(
    deps: &AdminBrowsingDeps,
    limit: Option<i64>,
    offset: Option<i64>,
) -> DomainResult<AdminTimelineOutcome> {
    let (limit, offset) = normalize_limit_offset(limit, offset)?;
    let stored = deps.browsing.list_all_posts(limit, offset).await?;
    let total_count = deps.browsing.count_all_posts().await?;
    let posts = sign_admin_posts(deps, stored).await?;
    Ok(AdminTimelineOutcome { posts, total_count, limit, offset })
}

/// sd27-13〜14・sd28: 管理者向け投稿詳細とコメント一覧を取得する(公開範囲制限なし)。
pub async fn get_post_detail(
    deps: &AdminBrowsingDeps,
    post_id: PostId,
) -> DomainResult<AdminPostDetailOutcome> {
    let stored_post = deps.browsing.find_post_by_id(post_id).await?.ok_or(DomainError::NotFound)?;
    let stored_comments = deps.browsing.list_comments_by_post_id(post_id).await?;
    let mut combined = Vec::with_capacity(1 + stored_comments.len());
    combined.push(stored_post);
    combined.extend(stored_comments);
    let mut signed = sign_admin_posts(deps, combined).await?;
    let post = signed.remove(0);
    Ok(AdminPostDetailOutcome { post, comments: signed })
}

/// 1 ページ分の添付を一括署名し、発行できなかった 1 件だけ外して一覧全体は 500 にしない(ADR-0069)。
async fn sign_admin_posts(
    deps: &AdminBrowsingDeps,
    stored_list: Vec<StoredAdminPostItem>,
) -> DomainResult<Vec<AdminPostItem>> {
    let paths: Vec<String> =
        stored_list.iter().flat_map(|s| s.media.iter().map(|m| m.storage_path.clone())).collect();
    let urls = if paths.is_empty() {
        Vec::new()
    } else {
        deps.media_storage.issue_download_urls(&paths).await?
    };
    if urls.len() != paths.len() {
        return Err(DomainError::Internal(
            "署名付き閲覧 URL の件数が保存先の件数と合わない".into(),
        ));
    }
    let mut urls = urls.into_iter();
    let mut out = Vec::with_capacity(stored_list.len());
    for stored in stored_list {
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
        out.push(stored.into_admin_post_item(media));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use async_trait::async_trait;
    use chrono::{DateTime, TimeZone, Utc};

    use super::*;
    use crate::domain::admin_browsing::AdminUserState;
    use crate::domain::media::{IssuedUploadUrl, MediaKind, StoredObjectInfo};
    use crate::domain::post::{PostAuthor, PostVisibility, StoredPostMedia};
    use crate::domain::user::{UserId, UserType};

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 17, 12, 0, 0).single().expect("valid")
    }

    struct FakeMedia {
        missing_path: Option<String>,
    }

    #[async_trait]
    impl MediaStorage for FakeMedia {
        async fn issue_upload_url(
            &self,
            _storage_path: &str,
            _content_type: &str,
            _max_bytes: u64,
        ) -> DomainResult<IssuedUploadUrl> {
            unreachable!()
        }
        async fn issue_download_urls(
            &self,
            storage_paths: &[String],
        ) -> DomainResult<Vec<Option<String>>> {
            Ok(storage_paths
                .iter()
                .map(|p| {
                    if self.missing_path.as_deref() == Some(p.as_str()) {
                        None
                    } else {
                        Some(format!("https://signed.example/{p}"))
                    }
                })
                .collect())
        }
        async fn stat(&self, _storage_path: &str) -> DomainResult<Option<StoredObjectInfo>> {
            unreachable!()
        }
    }

    #[derive(Default)]
    struct FakeBrowsing {
        users: Vec<AdminSearchUserItem>,
        posts: Vec<StoredAdminPostItem>,
        comments: Vec<StoredAdminPostItem>,
        last_keyword: Mutex<Option<String>>,
    }

    #[async_trait]
    impl AdminBrowsingRepo for FakeBrowsing {
        async fn search_users(
            &self,
            keyword: &str,
            _limit: i64,
            _offset: i64,
        ) -> DomainResult<Vec<AdminSearchUserItem>> {
            *self.last_keyword.lock().expect("lock") = Some(keyword.into());
            Ok(self.users.clone())
        }
        async fn search_posts(
            &self,
            keyword: &str,
            _limit: i64,
            _offset: i64,
        ) -> DomainResult<Vec<StoredAdminPostItem>> {
            *self.last_keyword.lock().expect("lock") = Some(keyword.into());
            Ok(self.posts.clone())
        }
        async fn list_all_posts(
            &self,
            _limit: i64,
            _offset: i64,
        ) -> DomainResult<Vec<StoredAdminPostItem>> {
            Ok(self.posts.clone())
        }
        async fn count_all_posts(&self) -> DomainResult<i64> {
            Ok(self.posts.len() as i64)
        }
        async fn find_post_by_id(
            &self,
            post_id: PostId,
        ) -> DomainResult<Option<StoredAdminPostItem>> {
            Ok(self.posts.iter().find(|p| p.post_id == post_id).cloned())
        }
        async fn list_comments_by_post_id(
            &self,
            _post_id: PostId,
        ) -> DomainResult<Vec<StoredAdminPostItem>> {
            Ok(self.comments.clone())
        }
    }

    fn sample_post(id: i64, media_paths: &[&str]) -> StoredAdminPostItem {
        StoredAdminPostItem {
            post_id: PostId(id),
            reply_to_id: None,
            author: PostAuthor {
                user_id: UserId(1),
                display_name: "山田太郎".into(),
                user_type: UserType::Student,
                college: Some("ITカレッジ".into()),
                department_name: Some("情報処理科".into()),
                grade: Some(2),
                icon_url: None,
            },
            author_email: "a024c0001@g.neec.ac.jp".into(),
            author_state: AdminUserState::Active,
            body: "学科限定のお知らせ".into(),
            place: None,
            visibility: PostVisibility::SelectedDepartments,
            visibility_department_names: vec!["情報処理科".into()],
            posted_at: now(),
            updated_at: None,
            is_pinned: false,
            like_count: 1,
            share_count: 0,
            comment_count: 0,
            media: media_paths
                .iter()
                .enumerate()
                .map(|(i, p)| StoredPostMedia {
                    sort_order: (i + 1) as i32,
                    file_kind: MediaKind::Photo,
                    storage_path: (*p).into(),
                })
                .collect(),
            poll: None,
        }
    }

    #[tokio::test]
    async fn sd27_検索は前後空白を除去し空キーワードや不正limitを400で断る() {
        let repo = Arc::new(FakeBrowsing {
            users: vec![AdminSearchUserItem {
                user_id: UserId(1),
                display_name: Some("山田太郎".into()),
                email: "a024c0001@g.neec.ac.jp".into(),
                user_type: UserType::Student,
                student_number: Some("a024c0001".into()),
                generation: 1,
                college: Some("ITカレッジ".into()),
                department_name: Some("情報処理科".into()),
                grade: Some(2),
                bio: None,
                state: AdminUserState::Active,
                suspend_reason: None,
                suspended_at: None,
                created_at: now(),
            }],
            posts: vec![sample_post(10, &["posts/a.jpg", "posts/missing.jpg"])],
            ..Default::default()
        });
        let deps = AdminBrowsingDeps {
            browsing: repo.clone(),
            media_storage: Arc::new(FakeMedia { missing_path: Some("posts/missing.jpg".into()) }),
        };

        assert!(matches!(
            search_users(&deps, "  　 ", None, None).await,
            Err(DomainError::Invalid(_))
        ));
        assert!(matches!(
            search_posts(&deps, "テスト", Some(0), None).await,
            Err(DomainError::Invalid(_))
        ));

        let users = search_users(&deps, "　山田　", None, None).await.expect("users");
        assert_eq!(users.len(), 1);
        assert_eq!(repo.last_keyword.lock().expect("lock").as_deref(), Some("山田"));

        // 1 件の添付署名失敗があってもその添付だけ外して返す
        let posts = search_posts(&deps, "お知らせ", None, None).await.expect("posts");
        assert_eq!(posts.len(), 1);
        assert_eq!(posts[0].media.len(), 1);
        assert_eq!(posts[0].media[0].url, "https://signed.example/posts/a.jpg");
    }

    #[tokio::test]
    async fn sd28_タイムラインと投稿詳細が取得でき存在しない_idは404を返す() {
        let repo = Arc::new(FakeBrowsing {
            posts: vec![sample_post(10, &["posts/ok.jpg"])],
            comments: vec![sample_post(11, &[])],
            ..Default::default()
        });
        let deps = AdminBrowsingDeps {
            browsing: repo,
            media_storage: Arc::new(FakeMedia { missing_path: None }),
        };

        let tl = list_timeline(&deps, Some(20), Some(0)).await.expect("timeline");
        assert_eq!(tl.total_count, 1);
        assert_eq!(tl.posts.len(), 1);
        assert_eq!(tl.posts[0].media[0].url, "https://signed.example/posts/ok.jpg");

        let detail = get_post_detail(&deps, PostId(10)).await.expect("detail");
        assert_eq!(detail.post.post_id, PostId(10));
        assert_eq!(detail.comments.len(), 1);

        assert!(matches!(get_post_detail(&deps, PostId(999)).await, Err(DomainError::NotFound)));
    }
}
