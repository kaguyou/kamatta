//! 写真・動画ストレージのドメイン規則と trait(ADR-0016・ADR-0069・product-specs/投稿とDM.md)。
use std::collections::HashSet;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::domain::auto_login_token::AdminId;
use crate::domain::error::{DomainError, DomainResult};
use crate::domain::user::UserId;

/// 写真の最大添付枚数(product-specs/投稿とDM.md)。
pub const MAX_PHOTO_COUNT: usize = 4;
/// 動画の最大添付数(product-specs/投稿とDM.md)。
pub const MAX_VIDEO_COUNT: usize = 1;
/// 写真 1 枚の上限(2 MB)。アプリが長い辺 1080px の JPEG に縮めてから送る(product-specs/投稿とDM.md)。
/// Supabase 無料枠のファイル置き場(1 GB)に収めるため。アプリの `MediaLimits` と同じ値にする。
pub const MAX_PHOTO_BYTES: u64 = 2 * 1024 * 1024;
/// 管理者プロフィール画像の最大容量(sd35: JPG/PNG・5 MB 以下)。
pub const MAX_ADMIN_PROFILE_IMAGE_BYTES: u64 = 5 * 1024 * 1024;
/// 動画 1 本の上限(10 MB。product-specs/投稿とDM.md)。長さ(15 秒まで)は backend では見られないので、アプリが確かめる(ADR-0101)。
pub const MAX_VIDEO_BYTES: u64 = 10 * 1024 * 1024;
/// `post_media_files.file_url` の最大文字数(`VARCHAR(500)`)。
pub const MAX_STORAGE_PATH_CHARS: usize = 500;
/// 署名付きアップロード URL の有効秒数。
pub const UPLOAD_URL_TTL_SECS: u64 = 300;
/// 署名付き閲覧 URL の有効秒数。
pub const DOWNLOAD_URL_TTL_SECS: u64 = 3600;

/// 写真・動画の種類(`post_media_files.file_kind`: 1=写真、2=動画)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(i32)]
pub enum MediaKind {
    Photo = 1,
    Video = 2,
}

impl MediaKind {
    pub fn code(self) -> i32 {
        self as i32
    }

    pub fn max_count(self) -> usize {
        match self {
            Self::Photo => MAX_PHOTO_COUNT,
            Self::Video => MAX_VIDEO_COUNT,
        }
    }

    pub fn max_bytes(self) -> u64 {
        match self {
            Self::Photo => MAX_PHOTO_BYTES,
            Self::Video => MAX_VIDEO_BYTES,
        }
    }
}

impl TryFrom<i32> for MediaKind {
    type Error = DomainError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::Photo),
            2 => Ok(Self::Video),
            other => Err(DomainError::Internal(format!("file_kind が想定外: {other}"))),
        }
    }
}

/// sd04-20: 一時アップロード URL 発行要求の 1 ファイル分。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct UploadFileSpec {
    pub content_type: String,
    pub size_bytes: u64,
}

/// sd04-22: 発行した一時アップロード URL 1 件分。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct IssuedUploadUrl {
    pub upload_url: String,
    pub storage_path: String,
    pub method: String,
    pub content_type: String,
    pub expires_in_secs: u64,
}

/// sd04-21: 種類・件数・容量を検証し、拡張子一覧を返す。
pub fn validate_upload_request(
    kind: MediaKind,
    files: &[UploadFileSpec],
) -> DomainResult<Vec<&'static str>> {
    if files.is_empty() {
        return Err(DomainError::Invalid("添付ファイルが 1 件も指定されていない".into()));
    }
    if files.len() > kind.max_count() {
        return Err(DomainError::Invalid(match kind {
            MediaKind::Photo => format!("写真は {MAX_PHOTO_COUNT} 枚まで添付できる"),
            MediaKind::Video => format!("動画は {MAX_VIDEO_COUNT} 本まで添付できる"),
        }));
    }
    let max_bytes = kind.max_bytes();
    let mut extensions = Vec::with_capacity(files.len());
    for file in files {
        if file.size_bytes == 0 {
            return Err(DomainError::Invalid("ファイル容量は 1 バイト以上にする".into()));
        }
        if file.size_bytes > max_bytes {
            return Err(DomainError::Invalid(format!(
                "ファイル容量が上限({max_bytes} バイト)を超えている"
            )));
        }
        let ext = extension_for(kind, &file.content_type).ok_or_else(|| {
            DomainError::Invalid(format!("対応していないファイル形式: {}", file.content_type))
        })?;
        extensions.push(ext);
    }
    Ok(extensions)
}

/// ADR-0069 の許可形式なら拡張子を返す(種類ごと。大文字小文字と前後の空白は無視する)。
fn extension_for(kind: MediaKind, content_type: &str) -> Option<&'static str> {
    let mime = content_type.trim().to_ascii_lowercase();
    match (kind, mime.as_str()) {
        (MediaKind::Photo, "image/jpeg") => Some("jpg"),
        (MediaKind::Photo, "image/png") => Some("png"),
        (MediaKind::Photo, "image/webp") => Some("webp"),
        (MediaKind::Photo, "image/gif") => Some("gif"),
        (MediaKind::Video, "video/mp4") => Some("mp4"),
        (MediaKind::Video, "video/quicktime") => Some("mov"),
        (MediaKind::Video, "video/webm") => Some("webm"),
        _ => None,
    }
}

/// ストレージに実際に置かれたファイルの大きさと種類(sd04-24 の確認用。ADR-0069)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredObjectInfo {
    pub size_bytes: u64,
    /// ストレージが記録した Content-Type。分からなければ `None`(許可しない)。
    pub content_type: Option<String>,
}

/// sd04-24: アップロード済みのファイルが ADR-0069 の上限(容量・形式)を守っているかを確かめる。
/// 署名付きアップロード URL では容量と形式を縛れないため、投稿の時点でここを通す。
pub fn validate_stored_object(
    kind: MediaKind,
    storage_path: &str,
    info: &StoredObjectInfo,
) -> DomainResult<()> {
    validate_stored_object_within(kind, storage_path, info, kind.max_bytes())
}

/// [`validate_stored_object`] の上限を変えられる形。管理者プロフィール画像は写真の上限(2 MB)ではなく 5 MB で見る。
fn validate_stored_object_within(
    kind: MediaKind,
    storage_path: &str,
    info: &StoredObjectInfo,
    max_bytes: u64,
) -> DomainResult<()> {
    if info.size_bytes == 0 {
        return Err(DomainError::Invalid(format!("添付ファイルが空: {storage_path}")));
    }
    if info.size_bytes > max_bytes {
        return Err(DomainError::Invalid(format!(
            "添付ファイルの容量が上限({max_bytes} バイト)を超えている: {storage_path}"
        )));
    }
    let allowed = info.content_type.as_deref().is_some_and(|ct| extension_for(kind, ct).is_some());
    if !allowed {
        return Err(DomainError::Invalid(format!(
            "添付ファイルの形式が対応していない: {storage_path}"
        )));
    }
    Ok(())
}

/// sd04-24: 投稿に登録する保存先一覧を検証する(自分のアップロード領域配下のみ許可)。
pub fn validate_post_media_paths(
    author_id: UserId,
    kind: MediaKind,
    paths: &[String],
) -> DomainResult<Vec<String>> {
    let required_prefix = format!("posts/{}/", author_id.0);
    validate_media_paths_with_prefix(&required_prefix, kind, paths)
}

/// sd18-20: DM に登録する保存先一覧を検証する(自分のアップロード領域配下のみ許可)。
pub fn validate_dm_media_paths(
    sender_id: UserId,
    kind: MediaKind,
    paths: &[String],
) -> DomainResult<Vec<String>> {
    let required_prefix = format!("dm/{}/", sender_id.0);
    validate_media_paths_with_prefix(&required_prefix, kind, paths)
}

fn validate_media_paths_with_prefix(
    required_prefix: &str,
    kind: MediaKind,
    paths: &[String],
) -> DomainResult<Vec<String>> {
    if paths.is_empty() {
        return Err(DomainError::Invalid("添付ファイルの保存先が空".into()));
    }
    if paths.len() > kind.max_count() {
        return Err(DomainError::Invalid(match kind {
            MediaKind::Photo => format!("写真は {MAX_PHOTO_COUNT} 枚まで添付できる"),
            MediaKind::Video => format!("動画は {MAX_VIDEO_COUNT} 本まで添付できる"),
        }));
    }
    let mut seen = HashSet::with_capacity(paths.len());
    let mut normalized = Vec::with_capacity(paths.len());
    for raw in paths {
        let p = validate_single_scoped_path(raw, required_prefix)?;
        if !seen.insert(p.clone()) {
            return Err(DomainError::Invalid("同じファイルが重複指定されている".into()));
        }
        normalized.push(p);
    }
    Ok(normalized)
}

/// sd09-33: イベントのカバー画像保存先を検証する(自分のアップロード領域 `events/{user_id}/` 配下のみ許可)。
pub fn validate_event_cover_path(organizer_id: UserId, raw_path: &str) -> DomainResult<String> {
    let required_prefix = format!("events/{}/", organizer_id.0);
    validate_single_scoped_path(raw_path, &required_prefix)
}

fn validate_single_scoped_path(raw: &str, required_prefix: &str) -> DomainResult<String> {
    let p = raw.trim();
    if p.is_empty() || p.chars().count() > MAX_STORAGE_PATH_CHARS {
        return Err(DomainError::Invalid("保存先パスが不正".into()));
    }
    if !p.starts_with(required_prefix)
        || p.contains("..")
        || p.contains('\\')
        || p.bytes().any(|b| b.is_ascii_control())
    {
        return Err(DomainError::Invalid("保存先パスが不正".into()));
    }
    let rest = &p[required_prefix.len()..];
    if rest.is_empty() || rest.contains('/') {
        return Err(DomainError::Invalid("保存先パスが不正".into()));
    }
    Ok(p.to_string())
}

/// 写真・動画ストレージの抽象(ADR-0016・ADR-0069)。
/// 本番は `SupabaseMediaStorage`、開発時のみ `LocalDiskMediaStorage` を差し込む。
#[async_trait]
pub trait MediaStorage: Send + Sync {
    /// sd04-22: 指定した保存先への一時アップロード URL を発行する。
    async fn issue_upload_url(
        &self,
        storage_path: &str,
        content_type: &str,
        max_bytes: u64,
    ) -> DomainResult<IssuedUploadUrl>;

    /// sd03・sd05: 保存先の一覧から署名付き閲覧 URL をまとめて発行する。
    /// 戻り値は `storage_paths` と同じ順・同じ件数。発行できなかった保存先(無いファイルなど)は `None` にし、
    /// その理由は実装側(infra)がログに残す。ストレージ自体に届かないときだけ `Err` を返す。
    async fn issue_download_urls(
        &self,
        storage_paths: &[String],
    ) -> DomainResult<Vec<Option<String>>>;

    /// 保存先 1 件の署名付き閲覧 URL を発行する(発行できなければ `NotFound`)。
    async fn issue_download_url(&self, storage_path: &str) -> DomainResult<String> {
        self.issue_download_urls(&[storage_path.to_string()])
            .await?
            .into_iter()
            .next()
            .flatten()
            .ok_or(DomainError::NotFound)
    }

    /// sd04-24: 保存先に置かれたファイルの大きさと種類を返す。無ければ `None`。
    async fn stat(&self, storage_path: &str) -> DomainResult<Option<StoredObjectInfo>>;
}

/// 保存先パスが `profiles/` 配下のストレージパスか判定する(署名付き閲覧 URL 変換の対象)。
/// 外部 URL や別プレフィックス・パストラバーサルは対象外とし、閲覧時に `None` へ落とす。
pub fn is_profile_storage_path(raw: &str) -> bool {
    is_scoped_storage_prefix(raw, "profiles/")
}

/// 保存先パスが `events/` 配下のストレージパスか判定する(署名付き閲覧 URL 変換の対象)。
/// 外部 URL や別プレフィックス・パストラバーサルは対象外とし、閲覧時に `None` へ落とす。
pub fn is_event_cover_storage_path(raw: &str) -> bool {
    is_scoped_storage_prefix(raw, "events/")
}

fn is_scoped_storage_prefix(raw: &str, prefix: &str) -> bool {
    let Some(rest) = raw.strip_prefix(prefix) else {
        return false;
    };
    !rest.is_empty()
        && !rest.contains("..")
        && !rest.contains('\\')
        && !raw.bytes().any(|b| b.is_ascii_control() || b.is_ascii_whitespace())
}

/// 保存先パスが `admin-profiles/` 配下のストレージパスか判定する(sd35: 署名付き閲覧 URL 変換の対象)。
pub fn is_admin_profile_storage_path(raw: &str) -> bool {
    is_scoped_storage_prefix(raw, "admin-profiles/")
}

/// sd35-8・15: 管理者プロフィール画像の許可形式(JPG・PNG のみ)なら拡張子を返す。
fn admin_profile_extension_for(content_type: &str) -> Option<&'static str> {
    let mime = content_type.trim().to_ascii_lowercase();
    match mime.as_str() {
        "image/jpeg" => Some("jpg"),
        "image/png" => Some("png"),
        _ => None,
    }
}

/// sd35-15: 管理者プロフィール画像の一時アップロード URL 発行要求を検証する(JPG・PNG のみ、5 MB 以下)。
pub fn validate_admin_profile_upload_request(file: &UploadFileSpec) -> DomainResult<&'static str> {
    if file.size_bytes == 0 {
        return Err(DomainError::Invalid("ファイル容量は 1 バイト以上にする".into()));
    }
    if file.size_bytes > MAX_ADMIN_PROFILE_IMAGE_BYTES {
        return Err(DomainError::Invalid(format!(
            "ファイル容量が上限({MAX_ADMIN_PROFILE_IMAGE_BYTES} バイト)を超えている"
        )));
    }
    admin_profile_extension_for(&file.content_type).ok_or_else(|| {
        DomainError::Invalid(format!(
            "管理者プロフィール画像は JPG または PNG のみ対応している: {}",
            file.content_type
        ))
    })
}

/// sd35-18: アップロード済みの管理者プロフィール画像が JPG・PNG かつ 5 MB 以下かを確かめる。
pub fn validate_admin_profile_stored_object(
    storage_path: &str,
    info: &StoredObjectInfo,
) -> DomainResult<()> {
    validate_stored_object_within(
        MediaKind::Photo,
        storage_path,
        info,
        MAX_ADMIN_PROFILE_IMAGE_BYTES,
    )?;
    if info.size_bytes > MAX_ADMIN_PROFILE_IMAGE_BYTES {
        return Err(DomainError::Invalid(format!(
            "管理者プロフィール画像の容量が上限({MAX_ADMIN_PROFILE_IMAGE_BYTES} バイト)を超えている: {storage_path}"
        )));
    }
    let allowed =
        info.content_type.as_deref().is_some_and(|ct| admin_profile_extension_for(ct).is_some());
    if !allowed {
        return Err(DomainError::Invalid(format!(
            "管理者プロフィール画像は JPG または PNG のみ対応している: {storage_path}"
        )));
    }
    Ok(())
}

/// sd35-18〜19: 管理者プロフィール画像の指定を検証し、保存先パスを返す。
/// - 空・空白のみ: `Ok(None)`(初期画像へ戻す = NULL)
/// - `admin-profiles/{admin_id}/<filename>`: 本人の保存先パス(ADR-0069)。中身の確認(stat)は app で行う
/// - 外の `http(s)://` URL は受け付けない(sd20 と同じく種類・容量の確認を通らないため: product-specs/管理者.md)
pub fn validate_admin_profile_image_ref(
    admin_id: AdminId,
    raw: Option<&str>,
) -> DomainResult<Option<String>> {
    let Some(trimmed) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    if trimmed.chars().count() > MAX_STORAGE_PATH_CHARS {
        return Err(DomainError::Invalid(format!(
            "画像の保存先パスは {MAX_STORAGE_PATH_CHARS} 文字以内で指定してください"
        )));
    }
    if trimmed.bytes().any(|b| b.is_ascii_control() || b.is_ascii_whitespace()) {
        return Err(DomainError::Invalid("画像の保存先パスが不正です".into()));
    }
    let required_prefix = format!("admin-profiles/{}/", admin_id.0);
    if !trimmed.starts_with(&required_prefix) || trimmed.contains("..") || trimmed.contains('\\') {
        return Err(DomainError::Invalid(
            "画像はアップロードした保存先パスで指定してください".into(),
        ));
    }
    let rest = &trimmed[required_prefix.len()..];
    if rest.is_empty() || rest.contains('/') {
        return Err(DomainError::Invalid("画像の保存先パスが不正です".into()));
    }
    Ok(Some(trimmed.to_string()))
}

/// sd20-16〜20: プロフィール画像(アイコン・ヘッダー)の指定を検証し、保存先パスを返す。
/// - 空・空白のみ: `Ok(None)`(画像を消す)
/// - `profiles/{user_id}/<filename>`: 本人の保存先パス(ADR-0069)。中身の確認(stat)は app で行う
///
/// 外の URL(`http(s)://`)は受け付けない。図は「アップロードした保存先を渡す」だけで、外の URL は
/// 種類・大きさの確認を通らず、閲覧者の端末に学外のサーバの画像を読み込ませてしまうため。
pub fn validate_profile_image_ref(
    user_id: UserId,
    raw: Option<&str>,
) -> DomainResult<Option<String>> {
    let Some(trimmed) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    if trimmed.chars().count() > MAX_STORAGE_PATH_CHARS {
        return Err(DomainError::Invalid(format!(
            "画像の保存先パスは {MAX_STORAGE_PATH_CHARS} 文字以内で指定してください"
        )));
    }
    if trimmed.bytes().any(|b| b.is_ascii_control() || b.is_ascii_whitespace()) {
        return Err(DomainError::Invalid("画像の保存先パスが不正です".into()));
    }
    let required_prefix = format!("profiles/{}/", user_id.0);
    if !trimmed.starts_with(&required_prefix) || trimmed.contains("..") || trimmed.contains('\\') {
        return Err(DomainError::Invalid(
            "画像はアップロードした保存先パスで指定してください".into(),
        ));
    }
    let rest = &trimmed[required_prefix.len()..];
    if rest.is_empty() || rest.contains('/') {
        return Err(DomainError::Invalid("画像の保存先パスが不正です".into()));
    }
    Ok(Some(trimmed.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 写真4枚まで動画1本までの上限と形式を検証できる() {
        let ok_photos = vec![
            UploadFileSpec { content_type: "image/jpeg".into(), size_bytes: 1024 },
            UploadFileSpec { content_type: "image/png".into(), size_bytes: MAX_PHOTO_BYTES },
        ];
        assert_eq!(
            validate_upload_request(MediaKind::Photo, &ok_photos).expect("valid photos"),
            vec!["jpg", "png"]
        );

        let too_many_photos =
            vec![UploadFileSpec { content_type: "image/jpeg".into(), size_bytes: 100 }; 5];
        assert!(validate_upload_request(MediaKind::Photo, &too_many_photos).is_err());

        let too_big_photo = vec![UploadFileSpec {
            content_type: "image/jpeg".into(),
            size_bytes: MAX_PHOTO_BYTES + 1,
        }];
        assert!(validate_upload_request(MediaKind::Photo, &too_big_photo).is_err());

        let ok_video =
            vec![UploadFileSpec { content_type: "video/mp4".into(), size_bytes: MAX_VIDEO_BYTES }];
        assert_eq!(
            validate_upload_request(MediaKind::Video, &ok_video).expect("valid video"),
            vec!["mp4"]
        );

        let two_videos =
            vec![UploadFileSpec { content_type: "video/mp4".into(), size_bytes: 100 }; 2];
        assert!(validate_upload_request(MediaKind::Video, &two_videos).is_err());

        let mixed = vec![UploadFileSpec { content_type: "video/mp4".into(), size_bytes: 100 }];
        assert!(validate_upload_request(MediaKind::Photo, &mixed).is_err());
    }

    #[test]
    fn 置かれたファイルは容量と形式をadr0069の上限で確かめる() {
        let ok = StoredObjectInfo { size_bytes: 1024, content_type: Some("image/jpeg".into()) };
        assert!(validate_stored_object(MediaKind::Photo, "posts/1/a.jpg", &ok).is_ok());
        let upper = StoredObjectInfo { size_bytes: 1024, content_type: Some("Image/PNG".into()) };
        assert!(validate_stored_object(MediaKind::Photo, "posts/1/a.png", &upper).is_ok());

        let too_big = StoredObjectInfo {
            size_bytes: MAX_PHOTO_BYTES + 1,
            content_type: Some("image/jpeg".into()),
        };
        assert!(matches!(
            validate_stored_object(MediaKind::Photo, "posts/1/a.jpg", &too_big),
            Err(DomainError::Invalid(_))
        ));
        let empty = StoredObjectInfo { size_bytes: 0, content_type: Some("image/jpeg".into()) };
        assert!(validate_stored_object(MediaKind::Photo, "posts/1/a.jpg", &empty).is_err());
        let video_as_photo =
            StoredObjectInfo { size_bytes: 1024, content_type: Some("video/mp4".into()) };
        assert!(
            validate_stored_object(MediaKind::Photo, "posts/1/a.jpg", &video_as_photo).is_err()
        );
        let unknown = StoredObjectInfo { size_bytes: 1024, content_type: None };
        assert!(validate_stored_object(MediaKind::Photo, "posts/1/a.jpg", &unknown).is_err());
        let big_video = StoredObjectInfo {
            size_bytes: MAX_VIDEO_BYTES,
            content_type: Some("video/mp4".into()),
        };
        assert!(validate_stored_object(MediaKind::Video, "posts/1/a.mp4", &big_video).is_ok());
    }

    #[test]
    fn 保存先パスは本人のプレフィックス配下だけ許可する() {
        let uid = UserId(42);
        assert_eq!(
            validate_post_media_paths(uid, MediaKind::Photo, &["posts/42/abc.jpg".into()])
                .expect("valid path"),
            vec!["posts/42/abc.jpg"]
        );
        // 他人のパスやディレクトリトラバーサルは拒否
        assert!(
            validate_post_media_paths(uid, MediaKind::Photo, &["posts/99/abc.jpg".into()]).is_err()
        );
        assert!(
            validate_post_media_paths(uid, MediaKind::Photo, &["posts/42/../99/abc.jpg".into()])
                .is_err()
        );
        assert!(
            validate_post_media_paths(
                uid,
                MediaKind::Photo,
                &["posts/42/a.jpg".into(), "posts/42/a.jpg".into()]
            )
            .is_err()
        );

        // イベントカバー画像は events/{user_id}/ 配下のみ許可
        assert_eq!(
            validate_event_cover_path(uid, "events/42/cover.png").expect("valid cover"),
            "events/42/cover.png"
        );
        assert!(validate_event_cover_path(uid, "posts/42/cover.png").is_err());
        assert!(validate_event_cover_path(uid, "events/99/cover.png").is_err());
        assert!(validate_event_cover_path(uid, "events/42/../99/cover.png").is_err());
    }

    #[test]
    fn dmの保存先パスも本人のdmプレフィックス配下だけ許可する() {
        let uid = UserId(7);
        assert_eq!(
            validate_dm_media_paths(uid, MediaKind::Photo, &["dm/7/abc.jpg".into()])
                .expect("valid dm path"),
            vec!["dm/7/abc.jpg"]
        );
        assert!(
            validate_dm_media_paths(uid, MediaKind::Photo, &["posts/7/abc.jpg".into()]).is_err()
        );
        assert!(validate_dm_media_paths(uid, MediaKind::Photo, &["dm/8/abc.jpg".into()]).is_err());
    }

    #[test]
    fn プロフィール画像は本人の保存先パスと空だけを許可し外のurlは断る() {
        let uid = UserId(7);
        assert_eq!(validate_profile_image_ref(uid, None).expect("none"), None);
        assert_eq!(validate_profile_image_ref(uid, Some("   ")).expect("blank"), None);
        assert_eq!(
            validate_profile_image_ref(uid, Some("profiles/7/icon.png")).expect("storage"),
            Some("profiles/7/icon.png".into())
        );
        // 外の URL は http・https とも断る(ADR-0069 の確認を通らないため)
        assert!(validate_profile_image_ref(uid, Some("https://example.com/a.png")).is_err());
        assert!(validate_profile_image_ref(uid, Some("http://example.com/a.png")).is_err());
        // 他人の保存先・パストラバーサル・不正スキームは拒否
        assert!(validate_profile_image_ref(uid, Some("profiles/8/icon.png")).is_err());
        assert!(validate_profile_image_ref(uid, Some("profiles/7/../8/icon.png")).is_err());
        assert!(validate_profile_image_ref(uid, Some("javascript:alert(1)")).is_err());
        assert!(validate_profile_image_ref(uid, Some("https://")).is_err());
    }

    #[test]
    fn 管理者プロフィール画像はjpg_pngの5mb以下と本人の保存先パスだけを許可する() {
        let aid = AdminId(3);
        assert_eq!(
            validate_admin_profile_upload_request(&UploadFileSpec {
                content_type: "image/jpeg".into(),
                size_bytes: MAX_ADMIN_PROFILE_IMAGE_BYTES,
            })
            .expect("jpg 5mb"),
            "jpg"
        );
        assert_eq!(
            validate_admin_profile_upload_request(&UploadFileSpec {
                content_type: "Image/PNG".into(),
                size_bytes: 1024,
            })
            .expect("png"),
            "png"
        );
        // WebP・GIF・0B・5MB超は断る
        assert!(
            validate_admin_profile_upload_request(&UploadFileSpec {
                content_type: "image/webp".into(),
                size_bytes: 1024,
            })
            .is_err()
        );
        assert!(
            validate_admin_profile_upload_request(&UploadFileSpec {
                content_type: "image/png".into(),
                size_bytes: MAX_ADMIN_PROFILE_IMAGE_BYTES + 1,
            })
            .is_err()
        );
        assert!(
            validate_admin_profile_upload_request(&UploadFileSpec {
                content_type: "image/png".into(),
                size_bytes: 0,
            })
            .is_err()
        );

        // stat 検証も JPG/PNG・5MB 以下
        assert!(
            validate_admin_profile_stored_object(
                "admin-profiles/3/a.png",
                &StoredObjectInfo {
                    size_bytes: MAX_ADMIN_PROFILE_IMAGE_BYTES,
                    content_type: Some("image/png".into()),
                }
            )
            .is_ok()
        );
        assert!(
            validate_admin_profile_stored_object(
                "admin-profiles/3/a.png",
                &StoredObjectInfo {
                    size_bytes: MAX_ADMIN_PROFILE_IMAGE_BYTES + 1,
                    content_type: Some("image/png".into()),
                }
            )
            .is_err()
        );
        assert!(
            validate_admin_profile_stored_object(
                "admin-profiles/3/a.webp",
                &StoredObjectInfo { size_bytes: 1024, content_type: Some("image/webp".into()) }
            )
            .is_err()
        );

        // 保存先パスの検証
        assert_eq!(validate_admin_profile_image_ref(aid, None).expect("none"), None);
        assert_eq!(validate_admin_profile_image_ref(aid, Some("   ")).expect("blank"), None);
        assert_eq!(
            validate_admin_profile_image_ref(aid, Some("admin-profiles/3/avatar.png"))
                .expect("own path"),
            Some("admin-profiles/3/avatar.png".into())
        );
        assert!(validate_admin_profile_image_ref(aid, Some("https://example.com/a.png")).is_err());
        assert!(validate_admin_profile_image_ref(aid, Some("admin-profiles/4/a.png")).is_err());
        assert!(validate_admin_profile_image_ref(aid, Some("profiles/3/a.png")).is_err());
        assert!(
            validate_admin_profile_image_ref(aid, Some("admin-profiles/3/../4/a.png")).is_err()
        );
    }

    #[test]
    fn 閲覧署名対象のプレフィックス判定はprofilesとeventsの保存先だけを通す() {
        assert!(is_profile_storage_path("profiles/1/icon.png"));
        assert!(!is_profile_storage_path("profiles/"));
        assert!(!is_profile_storage_path("https://example.com/icon.png"));
        assert!(!is_profile_storage_path("events/1/cover.png"));
        assert!(!is_profile_storage_path("profiles/1/../2/icon.png"));

        assert!(is_event_cover_storage_path("events/1/cover.png"));
        assert!(!is_event_cover_storage_path("events/"));
        assert!(!is_event_cover_storage_path("https://example.com/cover.png"));
        assert!(!is_event_cover_storage_path("profiles/1/icon.png"));
        assert!(!is_event_cover_storage_path("events/1/../2/cover.png"));
    }
}
