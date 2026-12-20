// sd34 管理者プロフィール画面(権限は表示しない: ADR-0049)
import { useEffect, useState } from "react";
import { adminLogout } from "../api/auth";
import { ApiClientError, clearStoredToken, resolveAdminMediaUrl } from "../api/client";
import { fetchAdminProfile, type AdminProfile } from "../api/profile";
import { formatDateTime } from "../routes";

type AdminProfilePageProps = {
  onNavigateEdit: () => void;
  onLoggedOut: () => void;
  onProfileLoaded?: (profile: AdminProfile) => void;
};

export function AdminProfilePage({
  onNavigateEdit,
  onLoggedOut,
  onProfileLoaded,
}: AdminProfilePageProps) {
  const [profile, setProfile] = useState<AdminProfile | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [confirmLogout, setConfirmLogout] = useState(false);
  const [loggingOut, setLoggingOut] = useState(false);

  useEffect(() => {
    let active = true;
    fetchAdminProfile().then(
      (data) => {
        if (!active) return;
        setProfile(data);
        onProfileLoaded?.(data);
        setLoading(false);
      },
      (e: unknown) => {
        if (!active) return;
        if (e instanceof ApiClientError && e.status === 401) {
          clearStoredToken();
          onLoggedOut();
          return;
        }
        setError(e instanceof Error ? e.message : "プロフィールの取得に失敗しました。");
        setLoading(false);
      },
    );
    return () => {
      active = false;
    };
  }, [onLoggedOut, onProfileLoaded]);

  async function handleConfirmLogout() {
    setLoggingOut(true);
    setError(null);
    try {
      await adminLogout();
    } catch (e: unknown) {
      if (!(e instanceof ApiClientError && e.status === 401)) {
        setError(e instanceof Error ? e.message : "ログアウトに失敗しました。");
        setLoggingOut(false);
        return;
      }
    }
    clearStoredToken();
    onLoggedOut();
  }

  return (
    <section>
      <h2>管理者プロフィール</h2>
      {error && (
        <p role="alert" className="alert-error">
          {error}
        </p>
      )}
      {loading && <p>読み込み中...</p>}

      {!loading && profile && (
        <div className="card narrow-form">
          <div className="profile-header">
            {profile.image_url ? (
              <img
                src={resolveAdminMediaUrl(profile.image_url)}
                alt={profile.admin_name}
                className="profile-avatar"
              />
            ) : (
              <div className="profile-avatar placeholder" aria-label="初期画像">
                {profile.admin_name.slice(0, 1)}
              </div>
            )}
            <div>
              <h3>{profile.admin_name}</h3>
              <p className="muted">{profile.admin_email}</p>
            </div>
          </div>

          <dl className="detail-list">
            <dt>状態</dt>
            <dd>{profile.admin_status === "active" ? "利用中" : "停止中"}</dd>
            <dt>最終ログイン</dt>
            <dd>{formatDateTime(profile.last_login_at)}</dd>
            <dt>登録日時</dt>
            <dd>{formatDateTime(profile.created_at)}</dd>
          </dl>

          <div className="button-row">
            <button type="button" className="btn-primary" onClick={onNavigateEdit}>
              プロフィールを編集
            </button>
            <button type="button" className="btn-danger" onClick={() => setConfirmLogout(true)}>
              ログアウト
            </button>
          </div>
        </div>
      )}

      {confirmLogout && (
        <div className="modal-backdrop" role="dialog" aria-label="ログアウトの確認">
          <div className="card modal-card">
            <h3>ログアウトしますか？</h3>
            <p className="muted">自動ログイントークンを削除し、ログイン画面に戻ります。</p>
            <div className="button-row">
              <button
                type="button"
                className="btn-danger"
                disabled={loggingOut}
                onClick={() => void handleConfirmLogout()}
              >
                {loggingOut ? "ログアウト中..." : "ログアウトする"}
              </button>
              <button
                type="button"
                className="btn-secondary"
                disabled={loggingOut}
                onClick={() => setConfirmLogout(false)}
              >
                キャンセル
              </button>
            </div>
          </div>
        </div>
      )}
    </section>
  );
}
