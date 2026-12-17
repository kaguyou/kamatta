//! Supabase ストレージの `MediaStorage` 実装(ADR-0016・ADR-0069)。
//! `SUPABASE_SERVICE_ROLE_KEY` はこのモジュール内に閉じ込め、アプリや管理 Web へは一切出さない。
use async_trait::async_trait;
use serde::Deserialize;
use serde_json::json;

use crate::domain::error::{DomainError, DomainResult};
use crate::domain::media::{
    DOWNLOAD_URL_TTL_SECS, IssuedUploadUrl, MediaStorage, UPLOAD_URL_TTL_SECS,
};

pub struct SupabaseMediaStorage {
    client: reqwest::Client,
    supabase_url: String,
    service_role_key: String,
    bucket: String,
}

impl SupabaseMediaStorage {
    pub fn new(
        supabase_url: String,
        service_role_key: String,
        bucket: String,
    ) -> DomainResult<Self> {
        let client = reqwest::Client::builder()
            .build()
            .map_err(|e| DomainError::Internal(format!("HTTP クライアント初期化失敗: {e}")))?;
        Ok(Self {
            client,
            supabase_url: supabase_url.trim_end_matches('/').to_string(),
            service_role_key,
            bucket: bucket.trim().to_string(),
        })
    }

    fn resolve_storage_url(&self, raw: &str) -> String {
        if raw.starts_with("http://") || raw.starts_with("https://") {
            return raw.to_string();
        }
        if raw.starts_with("/storage/v1/") {
            return format!("{}{}", self.supabase_url, raw);
        }
        let path = raw.trim_start_matches('/');
        format!("{}/storage/v1/{}", self.supabase_url, path)
    }
}

#[derive(Deserialize)]
struct SignedUploadResponse {
    url: Option<String>,
    #[serde(rename = "signedURL")]
    signed_url_upper: Option<String>,
    #[serde(rename = "signedUrl")]
    signed_url_camel: Option<String>,
}

impl SignedUploadResponse {
    fn into_url(self) -> Option<String> {
        self.url.or(self.signed_url_upper).or(self.signed_url_camel)
    }
}

#[derive(Deserialize)]
struct SignedDownloadResponse {
    #[serde(rename = "signedURL")]
    signed_url_upper: Option<String>,
    #[serde(rename = "signedUrl")]
    signed_url_camel: Option<String>,
    url: Option<String>,
}

impl SignedDownloadResponse {
    fn into_url(self) -> Option<String> {
        self.signed_url_upper.or(self.signed_url_camel).or(self.url)
    }
}

#[async_trait]
impl MediaStorage for SupabaseMediaStorage {
    async fn issue_upload_url(
        &self,
        storage_path: &str,
        content_type: &str,
        _max_bytes: u64,
    ) -> DomainResult<IssuedUploadUrl> {
        let endpoint = format!(
            "{}/storage/v1/object/upload/sign/{}/{}",
            self.supabase_url,
            self.bucket,
            storage_path.trim_start_matches('/')
        );
        let res = self
            .client
            .post(&endpoint)
            .header("Authorization", format!("Bearer {}", self.service_role_key))
            .header("apikey", &self.service_role_key)
            .json(&json!({}))
            .send()
            .await
            .map_err(|e| DomainError::Internal(format!("Supabase upload sign 失敗: {e}")))?;

        if !res.status().is_success() {
            let status = res.status();
            let text = res.text().await.unwrap_or_default();
            return Err(DomainError::Internal(format!(
                "Supabase upload sign が {status} を返した: {text}"
            )));
        }

        let body: SignedUploadResponse = res
            .json()
            .await
            .map_err(|e| DomainError::Internal(format!("Supabase upload sign JSON 不正: {e}")))?;
        let raw_url = body
            .into_url()
            .ok_or_else(|| DomainError::Internal("Supabase upload sign に url が無い".into()))?;

        Ok(IssuedUploadUrl {
            upload_url: self.resolve_storage_url(&raw_url),
            storage_path: storage_path.to_string(),
            method: "PUT".into(),
            content_type: content_type.to_string(),
            expires_in_secs: UPLOAD_URL_TTL_SECS,
        })
    }

    async fn issue_download_url(&self, storage_path: &str) -> DomainResult<String> {
        let endpoint = format!(
            "{}/storage/v1/object/sign/{}/{}",
            self.supabase_url,
            self.bucket,
            storage_path.trim_start_matches('/')
        );
        let res = self
            .client
            .post(&endpoint)
            .header("Authorization", format!("Bearer {}", self.service_role_key))
            .header("apikey", &self.service_role_key)
            .json(&json!({ "expiresIn": DOWNLOAD_URL_TTL_SECS }))
            .send()
            .await
            .map_err(|e| DomainError::Internal(format!("Supabase download sign 失敗: {e}")))?;

        if !res.status().is_success() {
            let status = res.status();
            let text = res.text().await.unwrap_or_default();
            return Err(DomainError::Internal(format!(
                "Supabase download sign が {status} を返した: {text}"
            )));
        }

        let body: SignedDownloadResponse = res
            .json()
            .await
            .map_err(|e| DomainError::Internal(format!("Supabase download sign JSON 不正: {e}")))?;
        let raw_url = body.into_url().ok_or_else(|| {
            DomainError::Internal("Supabase download sign に signedURL が無い".into())
        })?;

        Ok(self.resolve_storage_url(&raw_url))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supabase_の相対署名パスを完全なurlに結合できる() {
        let s = SupabaseMediaStorage::new(
            "https://proj.supabase.co/".into(),
            "secret-key".into(),
            "kamatta-media".into(),
        )
        .expect("init");
        assert_eq!(
            s.resolve_storage_url("/object/upload/sign/kamatta-media/posts/1/a.jpg?token=xyz"),
            "https://proj.supabase.co/storage/v1/object/upload/sign/kamatta-media/posts/1/a.jpg?token=xyz"
        );
        assert_eq!(
            s.resolve_storage_url("/storage/v1/object/sign/kamatta-media/posts/1/a.jpg?token=xyz"),
            "https://proj.supabase.co/storage/v1/object/sign/kamatta-media/posts/1/a.jpg?token=xyz"
        );
        assert_eq!(
            s.resolve_storage_url("https://cdn.example/file.jpg"),
            "https://cdn.example/file.jpg"
        );
    }
}
