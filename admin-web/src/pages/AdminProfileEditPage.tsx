// sd35 管理者プロフィール編集画面(JPG/PNG・5 MB 以下・中央正方形切り抜き → 一時 URL 発行 → PUT → 保存)
import { useEffect, useState } from "react";
import { ApiClientError, resolveAdminMediaUrl } from "../api/client";
import {
  fetchAdminProfile,
  issueAdminProfileImageUploadUrl,
  updateAdminProfileImage,
  uploadAdminProfileImageBinary,
  type AdminProfile,
} from "../api/profile";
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

  return (
    <section>
      <h2>管理者プロフィール編集</h2>
      {loading && <p>読み込み中...</p>}
      {error && (
        <p role="alert" className="alert-error">
          {error}
        </p>
      )}

      {!loading && profile && (
        <form onSubmit={handleSubmit} className="card stack-form narrow-form" noValidate>
          <label>
            名前(変更不可)
            <input type="text" value={profile.admin_name} readOnly disabled />
          </label>
          <label>
            メールアドレス(変更不可)
            <input type="email" value={profile.admin_email} readOnly disabled />
          </label>
          <label>
            画像を選ぶ
            <input
              type="file"
              accept="image/jpeg,image/png"
              onChange={(e) => void handleFileChange(e)}
              disabled={saving || cropping}
            />
          </label>
          <p className="muted">
            JPG・PNG 形式、5 MB 以下に対応しています。選んだ画像は中央で正方形に切り抜かれます。
          </p>

          {cropping && <p className="muted">画像を切り抜いています...</p>}

          {previewUrl ? (
            <img src={previewUrl} alt="プレビュー" className="profile-avatar" />
          ) : (
            <div className="profile-avatar placeholder" aria-label="初期画像プレビュー">
              {profile.admin_name.slice(0, 1)}
            </div>
          )}

          <div className="button-row">
            <button
              type="button"
              className="btn-secondary"
              disabled={saving || cropping}
              onClick={handleDeleteImage}
            >
              画像を削除
            </button>
            <button type="submit" className="btn-primary" disabled={saving || cropping}>
              {saving ? "保存中..." : "保存"}
            </button>
            <button
              type="button"
              className="btn-secondary"
              disabled={saving || cropping}
              onClick={onCancel}
            >
              キャンセル
            </button>
          </div>
        </form>
      )}
    </section>
  );
}
