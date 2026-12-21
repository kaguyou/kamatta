// sd35 管理者プロフィール編集画面(JPG/PNG・5 MB 以下・中央正方形切り抜き → 一時 URL 発行 → PUT → 保存)
import { useEffect, useRef, useState } from "react";
import { ApiClientError, resolveAdminMediaUrl } from "../api/client";
import {
  fetchAdminProfile,
  issueAdminProfileImageUploadUrl,
  updateAdminProfileImage,
  uploadAdminProfileImageBinary,
  type AdminProfile,
} from "../api/profile";
import { ErrorBanner } from "../components/Banner";
import { CameraIcon, LockIcon, PersonIcon } from "../components/icons";
import {
  cropImageToSquare,
  validateAdminProfileImageFile,
  type CroppedSquareImage,
} from "../utils/imageCrop";

type AdminProfileEditPageProps = {
  onSaved: (profile: AdminProfile) => void;
  onCancel: () => void;
  onUnauthorized?: () => void;
  cropImage?: (file: File) => Promise<CroppedSquareImage>;
};

export function AdminProfileEditPage({
  onSaved,
  onCancel,
  onUnauthorized,
  cropImage = cropImageToSquare,
}: AdminProfileEditPageProps) {
  const [profile, setProfile] = useState<AdminProfile | null>(null);
  const [pendingImage, setPendingImage] = useState<CroppedSquareImage | null>(null);
  const [imageDeleted, setImageDeleted] = useState(false);
  const [cropping, setCropping] = useState(false);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    let active = true;
    fetchAdminProfile().then(
      (data) => {
        if (!active) return;
        setProfile(data);
        setLoading(false);
      },
      (e: unknown) => {
        if (!active) return;
        if (e instanceof ApiClientError && e.status === 401) {
          onUnauthorized?.();
          return;
        }
        setError(e instanceof Error ? e.message : "プロフィールの取得に失敗しました。");
        setLoading(false);
      },
    );
    return () => {
      active = false;
    };
  }, [onUnauthorized]);

  // sd35-7〜10: 画像を選び、JPG/PNG・5 MB 以下を確認して中央を正方形に切り抜いて表示する
  async function handleFileChange(e: React.ChangeEvent<HTMLInputElement>) {
    const file = e.target.files?.[0];
    // 同じファイルを選び直せるように value を戻す
    e.target.value = "";
    if (!file) return;

    const validationError = validateAdminProfileImageFile(file);
    if (validationError) {
      setError(validationError);
      return;
    }

    setCropping(true);
    setError(null);
    try {
      const cropped = await cropImage(file);
      setPendingImage(cropped);
      setImageDeleted(false);
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : "画像の読み込みに失敗しました。");
    } finally {
      setCropping(false);
    }
  }

  // sd35-11〜12: 変更後の画像を初期画像にして表示する
  function handleDeleteImage() {
    setPendingImage(null);
    setImageDeleted(true);
    setError(null);
  }

  // sd35-13〜26: 新しい画像があればアップロードし、プロフィール画像を更新して戻る
  async function handleSubmit(e: React.FormEvent<HTMLFormElement>) {
    e.preventDefault();
    if (!profile) return;

    setSaving(true);
    setError(null);
    try {
      let nextImagePath: string | null;
      if (pendingImage) {
        // sd35-14〜17: 一時アップロード URL 発行 → ストレージへ PUT 送信
        const issued = await issueAdminProfileImageUploadUrl(
          pendingImage.contentType,
          pendingImage.sizeBytes,
        );
        await uploadAdminProfileImageBinary(
          issued.upload_url,
          issued.content_type,
          pendingImage.blob,
        );
        nextImagePath = issued.storage_path;
      } else if (imageDeleted) {
        // sd35-19: 初期画像(NULL)にする
        nextImagePath = null;
      } else {
        // 画像を変更せずに保存した場合
        if (profile.image_storage_path) {
          nextImagePath = profile.image_storage_path;
        } else if (!profile.image_url) {
          nextImagePath = null;
        } else {
          onSaved(profile);
          return;
        }
      }

      const updated = await updateAdminProfileImage(nextImagePath);
      onSaved(updated);
    } catch (err: unknown) {
      if (err instanceof ApiClientError && err.status === 401) {
        onUnauthorized?.();
        return;
      }
      setError(err instanceof Error ? err.message : "プロフィールの更新に失敗しました。");
    } finally {
      setSaving(false);
    }
  }

  const previewUrl = pendingImage
    ? pendingImage.previewUrl
    : imageDeleted
      ? null
      : profile?.image_url
        ? resolveAdminMediaUrl(profile.image_url)
        : null;
  const busy = saving || cropping;

  return (
    <>
      <h1>プロフィールを編集</h1>
      {loading && <p className="loading">読み込み中...</p>}
      {error && <ErrorBanner>{error}</ErrorBanner>}

      {!loading && profile && (
        <form
          onSubmit={handleSubmit}
          className="card"
          style={{ boxSizing: "border-box", width: 560, padding: 24, gap: 20 }}
          noValidate
        >
          <div style={{ display: "flex", flexDirection: "column", gap: 12 }}>
            <span className="lbl">プロフィール画像</span>
            <div className="row" style={{ gap: 24, alignItems: "center" }}>
              <div className="avw">
                {previewUrl ? (
                  <img
                    className="av-lg"
                    src={previewUrl}
                    alt={pendingImage ? "選んだ新しいプロフィール画像" : "現在のプロフィール画像"}
                  />
                ) : (
                  <div className="av-lg av-default" role="img" aria-label="初期画像">
                    <PersonIcon size={56} />
                  </div>
                )}
                {(pendingImage || imageDeleted) && <span className="newb">変更後</span>}
                <button
                  type="button"
                  className="cam"
                  aria-label="プロフィール画像を変更"
                  disabled={busy}
                  onClick={() => fileInputRef.current?.click()}
                >
                  <CameraIcon />
                </button>
              </div>
              <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
                <div className="row" style={{ gap: 8 }}>
                  <button
                    type="button"
                    className="btn s m"
                    disabled={busy}
                    onClick={() => fileInputRef.current?.click()}
                  >
                    画像を選ぶ
                  </button>
                  <button
                    type="button"
                    className="btn d m"
                    disabled={busy}
                    onClick={handleDeleteImage}
                  >
                    画像を削除
                  </button>
                </div>
                <div className="mut" style={{ lineHeight: 1.6 }}>
                  {cropping ? (
                    "画像を切り抜いています..."
                  ) : (
                    <>
                      JPG・PNG／5MBまで
                      <br />
                      正方形に切り取って表示されます
                    </>
                  )}
                </div>
              </div>
              {/* sd35-7: 画像を選ぶ(見えないファイル選択。上の 2 つのボタンから開く) */}
              <input
                ref={fileInputRef}
                type="file"
                accept="image/jpeg,image/png"
                aria-label="画像を選ぶ"
                hidden
                onChange={(e) => void handleFileChange(e)}
                disabled={busy}
              />
            </div>
          </div>

          <div style={{ display: "flex", flexDirection: "column", gap: 12 }}>
            <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
              <label className="lbl" htmlFor="pe-name">
                名前
              </label>
              <input id="pe-name" className="ro" value={profile.admin_name} readOnly disabled />
            </div>
            <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
              <label className="lbl" htmlFor="pe-mail">
                メールアドレス
              </label>
              <input id="pe-mail" className="ro" value={profile.admin_email} readOnly disabled />
            </div>
            <div className="mut" style={{ display: "flex", alignItems: "center", gap: 6 }}>
              <LockIcon />
              名前とメールアドレスはここでは変更できません
            </div>
          </div>

          <div className="row" style={{ justifyContent: "flex-end", gap: 8 }}>
            <button type="button" className="btn s" disabled={busy} onClick={onCancel}>
              キャンセル
            </button>
            <button type="submit" className="btn" disabled={busy}>
              {saving ? "保存中..." : "保存"}
            </button>
          </div>
        </form>
      )}
    </>
  );
}
