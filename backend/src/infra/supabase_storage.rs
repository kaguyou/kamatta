//! Supabase ストレージの `MediaStorage` 実装(ADR-0016・ADR-0069)。
//! `SUPABASE_SERVICE_ROLE_KEY` はこのモジュール内に閉じ込め、アプリや管理 Web へは一切出さない。
use async_trait::async_trait;
use serde::Deserialize;
use serde_json::json;

use crate::domain::error::{DomainError, DomainResult};
use crate::domain::media::{
    DOWNLOAD_URL_TTL_SECS, IssuedUploadUrl, MediaStorage, StoredObjectInfo, UPLOAD_URL_TTL_SECS,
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
        // Supabase が固まっても要求を止め続けない(infra/google.rs と同じ 10 秒)
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(10))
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

/// `POST /object/sign/{bucket}`(一括)の 1 件分。応答は配列そのもので、無いファイルは `error` が入り
/// `signedURL` が `null` になる(storage-js の `createSignedUrls` と同じ読み方)。順番は当てにせず `path` で対応づける。
#[derive(Deserialize)]
struct BatchSignedEntry {
    path: Option<String>,
    #[serde(rename = "signedURL")]
    signed_url: Option<String>,
    error: Option<String>,
}

/// `GET /object/info/{bucket}/{path}` の応答。版によって大きさと種類が上の段(`size`・`content_type`)にあるものと
/// `metadata`(`size`・`mimetype`)にあるものがあるので、両方を読む。
#[derive(Deserialize)]
struct ObjectInfoResponse {
    size: Option<u64>,
    content_type: Option<String>,
    #[serde(rename = "contentType")]
    content_type_camel: Option<String>,
    metadata: Option<ObjectInfoMetadata>,
}

#[derive(Deserialize)]
struct ObjectInfoMetadata {
    size: Option<u64>,
    #[serde(rename = "contentLength")]
    content_length: Option<u64>,
    mimetype: Option<String>,
}

impl ObjectInfoResponse {
    fn into_info(self) -> Option<StoredObjectInfo> {
        let meta = self.metadata;
        let size = self.size.or_else(|| meta.as_ref().and_then(|m| m.size.or(m.content_length)))?;
        let content_type =
            self.content_type.or(self.content_type_camel).or_else(|| meta.and_then(|m| m.mimetype));
        Some(StoredObjectInfo { size_bytes: size, content_type })
    }
}

/// Supabase Storage は「無い」を 404 で返す版と、400 + 本文の `"statusCode":"404"`(`not_found`)で返す版がある。
fn is_not_found(status: reqwest::StatusCode, body: &str) -> bool {
    if status == reqwest::StatusCode::NOT_FOUND {
        return true;
    }
    status == reqwest::StatusCode::BAD_REQUEST
        && (body.contains("\"statusCode\":\"404\"")
            || body.contains("not_found")
            || body.contains("NoSuchKey"))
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

    async fn issue_download_urls(
        &self,
        storage_paths: &[String],
    ) -> DomainResult<Vec<Option<String>>> {
        if storage_paths.is_empty() {
            return Ok(Vec::new());
        }
        // 一括の署名そのものが失敗しても(Supabase が落ちている・時間切れ)、一覧全体を 500 にせず
        // 添付をすべて外して返す。理由はログに残す(#148 のレビュー: 1 件の失敗で一覧を落とさない、の延長)
        match self.batch_sign(storage_paths).await {
            Ok(urls) => Ok(urls),
            Err(e) => {
                tracing::error!(error = %e, count = storage_paths.len(), "添付の一括署名に失敗したので、添付を外して返す");
                Ok(vec![None; storage_paths.len()])
            }
        }
    }

    async fn stat(&self, storage_path: &str) -> DomainResult<Option<StoredObjectInfo>> {
        let endpoint = format!(
            "{}/storage/v1/object/info/{}/{}",
            self.supabase_url,
            self.bucket,
            storage_path.trim_start_matches('/')
        );
        let res = self
            .client
            .get(&endpoint)
            .header("Authorization", format!("Bearer {}", self.service_role_key))
            .header("apikey", &self.service_role_key)
            .send()
            .await
            .map_err(|e| DomainError::Internal(format!("Supabase object info 失敗: {e}")))?;

        let status = res.status();
        if !status.is_success() {
            let text = res.text().await.unwrap_or_default();
            if is_not_found(status, &text) {
                return Ok(None);
            }
            return Err(DomainError::Internal(format!(
                "Supabase object info が {status} を返した: {text}"
            )));
        }
        let body: ObjectInfoResponse = res
            .json()
            .await
            .map_err(|e| DomainError::Internal(format!("Supabase object info JSON 不正: {e}")))?;
        body.into_info().map(Some).ok_or_else(|| {
            DomainError::Internal(format!("Supabase object info に size が無い: {storage_path}"))
        })
    }
}

impl SupabaseMediaStorage {
    /// `POST /storage/v1/object/sign/{bucket}` で 1 ページ分をまとめて署名する(パスごとに成否が返る)。
    async fn batch_sign(&self, storage_paths: &[String]) -> DomainResult<Vec<Option<String>>> {
        let paths: Vec<&str> = storage_paths.iter().map(|p| p.trim_start_matches('/')).collect();
        // 1 ページ分をまとめて 1 回で署名する(パスごとに成否が返る)
        let endpoint = format!("{}/storage/v1/object/sign/{}", self.supabase_url, self.bucket);
        let res = self
            .client
            .post(&endpoint)
            .header("Authorization", format!("Bearer {}", self.service_role_key))
            .header("apikey", &self.service_role_key)
            .json(&json!({ "expiresIn": DOWNLOAD_URL_TTL_SECS, "paths": paths }))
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

        let entries: Vec<BatchSignedEntry> = res
            .json()
            .await
            .map_err(|e| DomainError::Internal(format!("Supabase download sign JSON 不正: {e}")))?;
        Ok(self.match_batch_entries(&paths, entries))
    }

    /// 一括署名の応答を、渡したパスの順に並べ直す。発行できなかったパスはログに残して `None` にする。
    fn match_batch_entries(
        &self,
        paths: &[&str],
        entries: Vec<BatchSignedEntry>,
    ) -> Vec<Option<String>> {
        let mut out: Vec<Option<String>> = vec![None; paths.len()];
        let mut reasons: Vec<Option<String>> = vec![None; paths.len()];
        for entry in entries {
            // 順番は保証されていないので `path` だけで対応づける(`path` の無い応答は使わない。
            // 別のファイルの URL を付けるより、その添付を外す方がよい)。同じパスが 1 ページに
            // 2 回あっても(別の投稿が同じファイルを指す)、一致した位置を全部埋める
            let Some(p) = entry.path.as_deref() else {
                continue;
            };
            let slots: Vec<usize> =
                paths.iter().enumerate().filter(|(_, q)| **q == p).map(|(i, _)| i).collect();
            match entry.signed_url {
                Some(url) if entry.error.is_none() => {
                    let resolved = self.resolve_storage_url(&url);
                    for i in slots {
                        out[i] = Some(resolved.clone());
                    }
                }
                _ => {
                    let reason = entry.error.or_else(|| Some("signedURL が無い".into()));
                    for i in slots {
                        reasons[i] = reason.clone();
                    }
                }
            }
        }
        for (i, path) in paths.iter().enumerate() {
            if out[i].is_none() {
                let reason = reasons[i].as_deref().unwrap_or("応答に含まれない");
                tracing::warn!(
                    storage_path = %path,
                    reason = %reason,
                    "署名付き閲覧 URL を発行できなかった添付を外す"
                );
            }
        }
        out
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

    fn storage() -> SupabaseMediaStorage {
        SupabaseMediaStorage::new(
            "https://proj.supabase.co".into(),
            "secret-key".into(),
            "kamatta-media".into(),
        )
        .expect("init")
    }

    #[tokio::test]
    async fn 一括署名の要求そのものが失敗したら添付を外して返し500にしない() {
        // つながらない宛先(ポート 9)。要求が失敗しても、件数分の None を返す
        let s = SupabaseMediaStorage::new(
            "http://127.0.0.1:9".into(),
            "secret-key".into(),
            "kamatta-media".into(),
        )
        .expect("init");
        let urls = s
            .issue_download_urls(&["posts/1/a.jpg".to_string(), "posts/1/b.mp4".to_string()])
            .await
            .expect("一覧を落とさない");
        assert_eq!(urls, vec![None, None]);
    }

    #[test]
    fn 一括署名の応答はpathで対応づけパスごとの失敗を外して渡した順に並べる() {
        let s = storage();
        let entries: Vec<BatchSignedEntry> = serde_json::from_str(
            r#"[
              {"error": null, "path": "posts/1/c.jpg", "signedURL": "/object/sign/kamatta-media/posts/1/c.jpg?token=t3"},
              {"error": "Either the object does not exist or you do not have access to it", "path": "posts/1/missing.jpg", "signedURL": null},
              {"error": null, "path": null, "signedURL": "/object/sign/kamatta-media/posts/1/x.jpg?token=tx"},
              {"error": null, "path": "posts/1/a.jpg", "signedURL": "/object/sign/kamatta-media/posts/1/a.jpg?token=t1"}
            ]"#,
        )
        .expect("json");
        let out = s.match_batch_entries(
            &["posts/1/a.jpg", "posts/1/missing.jpg", "posts/1/c.jpg"],
            entries,
        );
        assert_eq!(
            out,
            vec![
                Some("https://proj.supabase.co/storage/v1/object/sign/kamatta-media/posts/1/a.jpg?token=t1".into()),
                None,
                Some("https://proj.supabase.co/storage/v1/object/sign/kamatta-media/posts/1/c.jpg?token=t3".into()),
            ]
        );
    }

    #[test]
    fn 同じパスが一括署名に2回あっても両方の位置に署名付きのアドレスを付ける() {
        // 別の投稿が同じファイルを指していても、手元のディスクの代わりと同じく両方に付ける
        let s = storage();
        let entries: Vec<BatchSignedEntry> = serde_json::from_str(
            r#"[
              {"error": null, "path": "posts/1/a.jpg", "signedURL": "/object/sign/kamatta-media/posts/1/a.jpg?token=t1"}
            ]"#,
        )
        .expect("json");
        let out =
            s.match_batch_entries(&["posts/1/a.jpg", "posts/2/b.jpg", "posts/1/a.jpg"], entries);
        let url =
            "https://proj.supabase.co/storage/v1/object/sign/kamatta-media/posts/1/a.jpg?token=t1";
        assert_eq!(out, vec![Some(url.into()), None, Some(url.into())]);
    }

    #[test]
    fn object_info_は上の段とmetadataのどちらの形でも大きさと種類を読む() {
        let top: ObjectInfoResponse = serde_json::from_str(
            r#"{"name":"posts/1/a.jpg","size":2048,"content_type":"image/jpeg"}"#,
        )
        .expect("json");
        assert_eq!(
            top.into_info(),
            Some(StoredObjectInfo { size_bytes: 2048, content_type: Some("image/jpeg".into()) })
        );
        let nested: ObjectInfoResponse = serde_json::from_str(
            r#"{"name":"a.mp4","metadata":{"size":4096,"mimetype":"video/mp4"}}"#,
        )
        .expect("json");
        assert_eq!(
            nested.into_info(),
            Some(StoredObjectInfo { size_bytes: 4096, content_type: Some("video/mp4".into()) })
        );
        let no_size: ObjectInfoResponse = serde_json::from_str(r#"{"name":"x"}"#).expect("json");
        assert_eq!(no_size.into_info(), None);
    }

    #[test]
    fn 無いファイルは404と400の本文のどちらでも見分ける() {
        assert!(is_not_found(reqwest::StatusCode::NOT_FOUND, ""));
        assert!(is_not_found(
            reqwest::StatusCode::BAD_REQUEST,
            r#"{"statusCode":"404","error":"not_found","message":"Object not found"}"#
        ));
        assert!(!is_not_found(reqwest::StatusCode::BAD_REQUEST, r#"{"message":"bad"}"#));
        assert!(!is_not_found(reqwest::StatusCode::INTERNAL_SERVER_ERROR, ""));
    }
}
