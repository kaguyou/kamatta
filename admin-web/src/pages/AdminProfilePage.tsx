// sd34 管理者プロフィール画面(P2-Admin-Profile。権限は表示しない: ADR-0049)
// ログアウト(sd34-9〜15)はデザインどおりサイドナビの下端(components/Layout.tsx・LogoutDialog.tsx)
import { useEffect, useState } from "react";
import { ApiClientError, clearStoredToken, resolveAdminMediaUrl } from "../api/client";
import { fetchAdminProfile, type AdminProfile } from "../api/profile";
import { ErrorBanner } from "../components/Banner";
import { PersonIcon } from "../components/icons";
import { KeyValue } from "../components/KeyValue";
import { formatDateTime } from "../utils/dateFormat";

type AdminProfilePageProps = {
  onNavigateEdit: () => void;
  /** 自動ログイントークンが切れていたとき(ログイン画面へ戻す) */
  onUnauthorized: () => void;
  onProfileLoaded?: (profile: AdminProfile) => void;
};

export function AdminProfilePage({
  onNavigateEdit,
  onUnauthorized,
  onProfileLoaded,
}: AdminProfilePageProps) {
  const [profile, setProfile] = useState<AdminProfile | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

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
          onUnauthorized();
          return;
        }
        setError(e instanceof Error ? e.message : "プロフィールの取得に失敗しました。");
        setLoading(false);
      },
    );
    return () => {
      active = false;
    };
  }, [onUnauthorized, onProfileLoaded]);

  return (
    <>
      <h1>管理者プロフィール</h1>
      {error && <ErrorBanner>{error}</ErrorBanner>}
      {loading && <p className="loading">読み込み中...</p>}

      {!loading && profile && (
        <div className="card" style={{ boxSizing: "border-box", width: 560, padding: 24, gap: 16 }}>
          <div className="row" style={{ gap: 14 }}>
            {profile.image_url ? (
              <img
                src={resolveAdminMediaUrl(profile.image_url)}
                alt={profile.admin_name}
                className="pav"
              />
            ) : (
              <div className="pav" role="img" aria-label="初期画像">
                <PersonIcon />
              </div>
            )}
            <div style={{ display: "flex", flexDirection: "column", gap: 2 }}>
              <div style={{ fontWeight: 700, fontSize: 18 }}>{profile.admin_name}</div>
            </div>
          </div>
          <div className="kv">
            <KeyValue label="メールアドレス" width={96}>
              {profile.admin_email}
            </KeyValue>
            <KeyValue label="最終ログイン" width={96}>
              {profile.last_login_at ? formatDateTime(profile.last_login_at) : "—"}
            </KeyValue>
          </div>
          <div className="row">
            <button type="button" className="btn s" onClick={onNavigateEdit}>
              プロフィールを編集
            </button>
          </div>
        </div>
      )}
    </>
  );
}
