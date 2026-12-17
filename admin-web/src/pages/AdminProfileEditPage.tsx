// sd35 管理者プロフィール編集画面(画像の実アップロードは別スライス。今回は画像 URL の保存・削除のみ)
import { useEffect, useState } from "react";
import { ApiClientError } from "../api/client";
import { fetchAdminProfile, updateAdminProfileImage, type AdminProfile } from "../api/profile";

type AdminProfileEditPageProps = {
  onSaved: (profile: AdminProfile) => void;
  onCancel: () => void;
  onUnauthorized?: () => void;
};

export function AdminProfileEditPage({
  onSaved,
  onCancel,
  onUnauthorized,
}: AdminProfileEditPageProps) {
  const [profile, setProfile] = useState<AdminProfile | null>(null);
  const [imageUrl, setImageUrl] = useState("");
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    fetchAdminProfile().then(
      (data) => {
        if (!active) return;
        setProfile(data);
        setImageUrl(data.image_url ?? "");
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

  async function handleSubmit(e: React.FormEvent<HTMLFormElement>) {
    e.preventDefault();
    const trimmed = imageUrl.trim();
    if (trimmed && !(trimmed.startsWith("https://") || trimmed.startsWith("http://"))) {
      setError("画像 URL は http:// または https:// で始まる形式で入力してください。");
      return;
    }

    setSaving(true);
    setError(null);
    try {
      const updated = await updateAdminProfileImage(trimmed ? trimmed : null);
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
            プロフィール画像 URL
            <input
              type="url"
              value={imageUrl}
              onChange={(e) => setImageUrl(e.target.value)}
              disabled={saving}
              placeholder="https://example.com/avatar.png"
              maxLength={500}
            />
          </label>
          <p className="muted">
            ※ 画像ファイルの実アップロード機能は後続スライスで追加予定です。現在は URL
            の設定・削除ができます。
          </p>

          {imageUrl.trim() ? (
            <img src={imageUrl.trim()} alt="プレビュー" className="profile-avatar" />
          ) : (
            <div className="profile-avatar placeholder" aria-label="初期画像プレビュー">
              {profile.admin_name.slice(0, 1)}
            </div>
          )}

          <div className="button-row">
            <button
              type="button"
              className="btn-secondary"
              disabled={saving}
              onClick={() => setImageUrl("")}
            >
              画像を削除
            </button>
            <button type="submit" className="btn-primary" disabled={saving}>
              {saving ? "保存中..." : "保存"}
            </button>
            <button type="button" className="btn-secondary" disabled={saving} onClick={onCancel}>
              キャンセル
            </button>
          </div>
        </form>
      )}
    </section>
  );
}
