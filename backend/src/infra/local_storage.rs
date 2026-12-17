//! ローカル開発専用のディスク保存 `MediaStorage` 実装(ADR-0069)。
//! `KAMATTA_DEV_AUTH=1` かつ Supabase 未設定のときだけ `entry` で組み立てる。Cloud Run では起動させない。
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use chrono::{DateTime, TimeDelta, Utc};

use crate::domain::auto_login_token::TokenGenerator;
use crate::domain::clock::Clock;
use crate::domain::error::{DomainError, DomainResult};
use crate::domain::media::{
    DOWNLOAD_URL_TTL_SECS, IssuedUploadUrl, MediaStorage, StoredObjectInfo, UPLOAD_URL_TTL_SECS,
};

#[derive(Clone)]
struct UploadGrant {
    storage_path: String,
    content_type: String,
    max_bytes: u64,
    expires_at: DateTime<Utc>,
}

#[derive(Clone)]
struct DownloadGrant {
    storage_path: String,
    expires_at: DateTime<Utc>,
}

/// ローカルディスクに一時保存し、backend の `/dev/media/*` への署名トークン付き URL を返す。
pub struct LocalDiskMediaStorage {
    base_dir: PathBuf,
    token_generator: Arc<dyn TokenGenerator>,
    clock: Arc<dyn Clock>,
    upload_grants: Mutex<HashMap<String, UploadGrant>>,
    download_grants: Mutex<HashMap<String, DownloadGrant>>,
    content_types: Mutex<HashMap<String, String>>,
}

impl LocalDiskMediaStorage {
    pub fn new(
        base_dir: PathBuf,
        token_generator: Arc<dyn TokenGenerator>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            base_dir,
            token_generator,
            clock,
            upload_grants: Mutex::new(HashMap::new()),
            download_grants: Mutex::new(HashMap::new()),
            content_types: Mutex::new(HashMap::new()),
        }
    }

    /// 既定の保存先(OS の一時ディレクトリ配下。リポジトリの作業ツリーを汚さない)。
    pub fn default_temp_dir() -> PathBuf {
        std::env::temp_dir().join("kamatta-local-media")
    }

    /// `/dev/media/upload/{token}` へ送られたバイナリを検証してローカルディスクに保存する。
    pub async fn accept_upload(&self, token: &str, bytes: &[u8]) -> DomainResult<()> {
        let now = self.clock.now();
        let grant = {
            let mut grants = self
                .upload_grants
                .lock()
                .map_err(|_| DomainError::Internal("upload_grants lock poisoned".into()))?;
            grants.remove(token)
        }
        .ok_or(DomainError::NotFound)?;

        if now > grant.expires_at {
            return Err(DomainError::NotFound);
        }
        if bytes.is_empty() {
            return Err(DomainError::Invalid("ファイルが空です".into()));
        }
        if bytes.len() as u64 > grant.max_bytes {
            return Err(DomainError::Invalid(format!(
                "ファイル容量が上限({} バイト)を超えています",
                grant.max_bytes
            )));
        }

        let target_path = resolve_safe_path(&self.base_dir, &grant.storage_path)?;
        if let Some(parent) = target_path.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|e| DomainError::Internal(format!("ディレクトリ作成失敗: {e}")))?;
        }
        tokio::fs::write(&target_path, bytes)
            .await
            .map_err(|e| DomainError::Internal(format!("ローカルメディア保存失敗: {e}")))?;

        let mut types = self
            .content_types
            .lock()
            .map_err(|_| DomainError::Internal("content_types lock poisoned".into()))?;
        types.insert(grant.storage_path, grant.content_type);
        Ok(())
    }

    /// `/dev/media/files/{token}` からの閲覧要求に応じ、`(content_type, bytes)` を返す。
    pub async fn read_download(&self, token: &str) -> DomainResult<(String, Vec<u8>)> {
        let now = self.clock.now();
        let grant = {
            let grants = self
                .download_grants
                .lock()
                .map_err(|_| DomainError::Internal("download_grants lock poisoned".into()))?;
            grants.get(token).cloned()
        }
        .ok_or(DomainError::NotFound)?;

        if now > grant.expires_at {
            return Err(DomainError::NotFound);
        }

        let target_path = resolve_safe_path(&self.base_dir, &grant.storage_path)?;
        let bytes = tokio::fs::read(&target_path).await.map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                DomainError::NotFound
            } else {
                DomainError::Internal(format!("ローカルメディア読み込み失敗: {e}"))
            }
        })?;
        let content_type = {
            let types = self
                .content_types
                .lock()
                .map_err(|_| DomainError::Internal("content_types lock poisoned".into()))?;
            types
                .get(&grant.storage_path)
                .cloned()
                .unwrap_or_else(|| guess_content_type(&grant.storage_path).to_string())
        };
        Ok((content_type, bytes))
    }
}

#[async_trait]
impl MediaStorage for LocalDiskMediaStorage {
    async fn issue_upload_url(
        &self,
        storage_path: &str,
        content_type: &str,
        max_bytes: u64,
    ) -> DomainResult<IssuedUploadUrl> {
        // 先にパス安全性を検証する
        let _ = resolve_safe_path(&self.base_dir, storage_path)?;
        let token = self.token_generator.generate()?.into_inner();
        let expires_at = self.clock.now() + TimeDelta::seconds(UPLOAD_URL_TTL_SECS as i64);
        {
            let mut grants = self
                .upload_grants
                .lock()
                .map_err(|_| DomainError::Internal("upload_grants lock poisoned".into()))?;
            grants.insert(
                token.clone(),
                UploadGrant {
                    storage_path: storage_path.to_string(),
                    content_type: content_type.to_string(),
                    max_bytes,
                    expires_at,
                },
            );
        }
        Ok(IssuedUploadUrl {
            upload_url: format!("/dev/media/upload/{token}"),
            storage_path: storage_path.to_string(),
            method: "PUT".into(),
            content_type: content_type.to_string(),
            expires_in_secs: UPLOAD_URL_TTL_SECS,
        })
    }

    /// Supabase の一括署名と同じく、無いファイル・不正なパスはその 1 件だけ `None` にする
    /// (本物が失敗する場合は代わりも失敗させる。ADR-0069)。
    async fn issue_download_urls(
        &self,
        storage_paths: &[String],
    ) -> DomainResult<Vec<Option<String>>> {
        let mut out = Vec::with_capacity(storage_paths.len());
        for storage_path in storage_paths {
            match self.issue_one_download_url(storage_path).await {
                Ok(url) => out.push(Some(url)),
                Err(DomainError::Internal(e)) => return Err(DomainError::Internal(e)),
                Err(e) => {
                    tracing::warn!(
                        storage_path = %storage_path,
                        reason = %e,
                        "署名付き閲覧 URL を発行できなかった添付を外す"
                    );
                    out.push(None);
                }
            }
        }
        Ok(out)
    }

    async fn stat(&self, storage_path: &str) -> DomainResult<Option<StoredObjectInfo>> {
        let target_path = resolve_safe_path(&self.base_dir, storage_path)?;
        let meta = match tokio::fs::metadata(&target_path).await {
            Ok(m) if m.is_file() => m,
            Ok(_) => return Ok(None),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => {
                return Err(DomainError::Internal(format!("ローカルメディアの確認失敗: {e}")));
            }
        };
        let content_type = {
            let types = self
                .content_types
                .lock()
                .map_err(|_| DomainError::Internal("content_types lock poisoned".into()))?;
            types.get(storage_path).cloned()
        };
        Ok(Some(StoredObjectInfo {
            size_bytes: meta.len(),
            content_type: content_type.or_else(|| match guess_content_type(storage_path) {
                "application/octet-stream" => None,
                known => Some(known.to_string()),
            }),
        }))
    }
}

impl LocalDiskMediaStorage {
    async fn issue_one_download_url(&self, storage_path: &str) -> DomainResult<String> {
        let target_path = resolve_safe_path(&self.base_dir, storage_path)?;
        match tokio::fs::metadata(&target_path).await {
            Ok(m) if m.is_file() => {}
            Ok(_) => return Err(DomainError::NotFound),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(DomainError::NotFound);
            }
            Err(e) => {
                return Err(DomainError::Internal(format!("ローカルメディアの確認失敗: {e}")));
            }
        }
        let token = self.token_generator.generate()?.into_inner();
        let expires_at = self.clock.now() + TimeDelta::seconds(DOWNLOAD_URL_TTL_SECS as i64);
        {
            let mut grants = self
                .download_grants
                .lock()
                .map_err(|_| DomainError::Internal("download_grants lock poisoned".into()))?;
            grants.insert(
                token.clone(),
                DownloadGrant { storage_path: storage_path.to_string(), expires_at },
            );
        }
        Ok(format!("/dev/media/files/{token}"))
    }
}

fn resolve_safe_path(base_dir: &Path, storage_path: &str) -> DomainResult<PathBuf> {
    let mut joined = base_dir.to_path_buf();
    let rel = Path::new(storage_path);
    let mut has_normal = false;
    for comp in rel.components() {
        match comp {
            Component::Normal(part) => {
                joined.push(part);
                has_normal = true;
            }
            _ => {
                return Err(DomainError::Invalid("保存先パスが不正です".into()));
            }
        }
    }
    if !has_normal {
        return Err(DomainError::Invalid("保存先パスが空です".into()));
    }
    Ok(joined)
}

fn guess_content_type(path: &str) -> &'static str {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        "image/jpeg"
    } else if lower.ends_with(".png") {
        "image/png"
    } else if lower.ends_with(".webp") {
        "image/webp"
    } else if lower.ends_with(".gif") {
        "image/gif"
    } else if lower.ends_with(".mp4") {
        "video/mp4"
    } else if lower.ends_with(".mov") {
        "video/quicktime"
    } else if lower.ends_with(".webm") {
        "video/webm"
    } else {
        "application/octet-stream"
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;

    use super::*;
    use crate::infra::crypto::CsprngTokenGenerator;

    struct FixedClock(DateTime<Utc>);
    impl Clock for FixedClock {
        fn now(&self) -> DateTime<Utc> {
            self.0
        }
    }

    #[tokio::test]
    async fn ローカルストレージは一時トークンでアップロードとダウンロードができる() {
        let dir = std::env::temp_dir().join(format!("kamatta-test-media-{}", std::process::id()));
        let now = Utc.with_ymd_and_hms(2026, 12, 17, 12, 0, 0).single().expect("valid");
        let storage = LocalDiskMediaStorage::new(
            dir.clone(),
            Arc::new(CsprngTokenGenerator),
            Arc::new(FixedClock(now)),
        );

        let issued = storage
            .issue_upload_url("posts/1/sample.jpg", "image/jpeg", 1024)
            .await
            .expect("issue");
        let token = issued.upload_url.strip_prefix("/dev/media/upload/").expect("prefix");
        storage.accept_upload(token, b"hello-jpeg").await.expect("upload");

        // 同じアップロードトークンは 1 回きり
        assert!(matches!(storage.accept_upload(token, b"again").await, Err(DomainError::NotFound)));

        let dl_url = storage.issue_download_url("posts/1/sample.jpg").await.expect("dl");
        let dl_token = dl_url.strip_prefix("/dev/media/files/").expect("dl prefix");
        let (ct, bytes) = storage.read_download(dl_token).await.expect("read");
        assert_eq!(ct, "image/jpeg");
        assert_eq!(bytes, b"hello-jpeg");

        // パストラバーサルは拒否
        assert!(storage.issue_upload_url("../escape.jpg", "image/jpeg", 1024).await.is_err());

        let _ = tokio::fs::remove_dir_all(&dir).await;
    }

    #[tokio::test]
    async fn ローカルストレージは無いファイルの署名とstatをsupabaseと同じく失敗させる() {
        let dir =
            std::env::temp_dir().join(format!("kamatta-test-media-stat-{}", std::process::id()));
        let now = Utc.with_ymd_and_hms(2026, 12, 17, 12, 0, 0).single().expect("valid");
        let storage = LocalDiskMediaStorage::new(
            dir.clone(),
            Arc::new(CsprngTokenGenerator),
            Arc::new(FixedClock(now)),
        );
        let issued =
            storage.issue_upload_url("posts/1/ok.png", "image/png", 1024).await.expect("issue");
        let token = issued.upload_url.strip_prefix("/dev/media/upload/").expect("prefix");
        storage.accept_upload(token, b"png-bytes").await.expect("upload");

        // 一括署名: 置いたファイルだけ URL が出て、無いファイルはその 1 件だけ None
        let urls = storage
            .issue_download_urls(&["posts/1/ok.png".into(), "posts/1/missing.jpg".into()])
            .await
            .expect("batch");
        assert_eq!(urls.len(), 2);
        assert!(urls[0].as_deref().is_some_and(|u| u.starts_with("/dev/media/files/")));
        assert_eq!(urls[1], None);
        assert!(matches!(
            storage.issue_download_url("posts/1/missing.jpg").await,
            Err(DomainError::NotFound)
        ));

        // stat: 大きさと、アップロード時の Content-Type を返す。無ければ None
        assert_eq!(
            storage.stat("posts/1/ok.png").await.expect("stat"),
            Some(StoredObjectInfo { size_bytes: 9, content_type: Some("image/png".into()) })
        );
        assert_eq!(storage.stat("posts/1/missing.jpg").await.expect("stat missing"), None);

        let _ = tokio::fs::remove_dir_all(&dir).await;
    }
}
