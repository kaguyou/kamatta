// sd30 管理者一覧画面(権限は表示しない: ADR-0049)
import { useEffect, useState } from "react";
import { fetchAdmins, requestSuspendAdmin, type AdminListItem } from "../api/admins";
import { ApiClientError } from "../api/client";
import { AdminAvatar } from "../components/AdminAvatar";
import { DoneBanner, ErrorBanner } from "../components/Banner";
import { Dialog } from "../components/Dialog";
import { KeyValue } from "../components/KeyValue";
import { formatDateTime } from "../utils/dateFormat";

type AdminListPageProps = {
  onNavigateAdd: () => void;
  onUnauthorized?: () => void;
};

export function AdminListPage({ onNavigateAdd, onUnauthorized }: AdminListPageProps) {
  const [admins, setAdmins] = useState<AdminListItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [detailAdmin, setDetailAdmin] = useState<AdminListItem | null>(null);
  const [suspendTarget, setSuspendTarget] = useState<AdminListItem | null>(null);
  const [reason, setReason] = useState("");
  const [reasonError, setReasonError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);

  useEffect(() => {
    let active = true;
    fetchAdmins().then(
      (list) => {
        if (!active) return;
        setAdmins(list);
        setLoading(false);
      },
      (e: unknown) => {
        if (!active) return;
        if (e instanceof ApiClientError && e.status === 401) {
          onUnauthorized?.();
          return;
        }
        setError(e instanceof Error ? e.message : "管理者一覧の取得に失敗しました。");
        setLoading(false);
      },
    );
    return () => {
      active = false;
    };
  }, [onUnauthorized]);

  async function handleSubmitSuspend() {
    if (!suspendTarget) return;
    if (!reason.trim()) {
      setReasonError("申請理由を入力してください。");
      return;
    }
    setSubmitting(true);
    setReasonError(null);
    try {
      await requestSuspendAdmin(suspendTarget.admin_id, reason.trim());
      setAdmins((prev) =>
        prev.map((a) =>
          a.admin_id === suspendTarget.admin_id ? { ...a, has_pending_suspend_request: true } : a,
        ),
      );
      setNotice(
        `${suspendTarget.admin_name} の停止を申請しました。他の管理者 2 名の承認後にすぐ停止されます。`,
      );
      setSuspendTarget(null);
      setReason("");
    } catch (err: unknown) {
      if (err instanceof ApiClientError && err.status === 401) {
        onUnauthorized?.();
        return;
      }
      setReasonError(err instanceof Error ? err.message : "停止申請に失敗しました。");
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <>
      <div className="row sp">
        <h1>管理者一覧</h1>
        <button type="button" className="btn" onClick={onNavigateAdd}>
          管理者を追加
        </button>
      </div>

      {notice && <DoneBanner>{notice}</DoneBanner>}
      {error && <ErrorBanner>{error}</ErrorBanner>}
      {loading && <p className="loading">読み込み中...</p>}

      {!loading && !error && (
        <div className="card">
          <table className="admins">
            <thead>
              <tr>
                <th>名前</th>
                <th>最終ログイン</th>
                <th></th>
              </tr>
            </thead>
            <tbody>
              {admins.map((admin) => {
                const suspended = admin.admin_status !== "active";
                return (
                  <tr key={admin.admin_id}>
                    <td>
                      {admin.admin_name}
                      {admin.is_self && <span className="tg">自分</span>}
                      {suspended && <span className="tg w">停止中</span>}
                      {!suspended && admin.has_pending_suspend_request && (
                        <span className="tg w">停止申請中</span>
                      )}
                    </td>
                    <td>
                      {admin.last_login_at ? formatDateTime(admin.last_login_at) : "未ログイン"}
                    </td>
                    <td>
                      <div className="row">
                        <button
                          type="button"
                          className="btn s m"
                          onClick={() => setDetailAdmin(admin)}
                        >
                          詳細
                        </button>
                        {!admin.is_self && (
                          // 停止中・停止申請中は押せない(デザインの「管理者 D」)
                          <button
                            type="button"
                            className="btn d m"
                            disabled={suspended || admin.has_pending_suspend_request}
                            onClick={() => {
                              setSuspendTarget(admin);
                              setReason("");
                              setReasonError(null);
                            }}
                          >
                            停止申請
                          </button>
                        )}
                      </div>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}

      {detailAdmin && (
        <Dialog title={detailAdmin.admin_name} size="lg" onClose={() => setDetailAdmin(null)}>
          {/* sd30: 一覧・詳細の image_url は署名付きの閲覧 URL(期限つき) */}
          <AdminAvatar imageUrl={detailAdmin.image_url} name={detailAdmin.admin_name} />
          <div className="kv" style={{ marginTop: 8 }}>
            <KeyValue label="メールアドレス" width={96}>
              {detailAdmin.admin_email}
            </KeyValue>
            <KeyValue label="状態" width={96}>
              {detailAdmin.admin_status === "active" ? "利用中" : "停止中"}
            </KeyValue>
            <KeyValue label="最終ログイン" width={96}>
              {detailAdmin.last_login_at ? formatDateTime(detailAdmin.last_login_at) : "未ログイン"}
            </KeyValue>
            <KeyValue label="登録日時" width={96}>
              {formatDateTime(detailAdmin.created_at)}
            </KeyValue>
            <KeyValue label="管理者ID" width={96}>
              #{detailAdmin.admin_id}
            </KeyValue>
          </div>
          <div className="row acts">
            <button type="button" className="btn s" onClick={() => setDetailAdmin(null)}>
              閉じる
            </button>
          </div>
        </Dialog>
      )}

      {suspendTarget && (
        // sd30: 停止申請の入力(P2-Admin-List-Suspend)
        <Dialog
          title={`${suspendTarget.admin_name} の停止を申請しますか？`}
          onClose={submitting ? undefined : () => setSuspendTarget(null)}
        >
          <div className="t" style={{ color: "var(--sub)" }}>
            申請者以外の管理者2名が承認すると、自動で停止されます。
          </div>
          <div className="fld" style={{ marginTop: 8 }}>
            <label htmlFor="sp-rs">
              申請理由
              <span style={{ fontWeight: 400, fontSize: 12, color: "var(--danger-ink)" }}>
                （必須）
              </span>
            </label>
            <textarea
              id="sp-rs"
              className="in"
              style={{
                boxSizing: "border-box",
                height: 96,
                padding: "12px 14px",
                lineHeight: 1.6,
                resize: "none",
              }}
              value={reason}
              onChange={(e) => setReason(e.target.value)}
              disabled={submitting}
            />
          </div>
          {reasonError && (
            <div className="t" role="alert" style={{ color: "var(--danger-ink)" }}>
              {reasonError}
            </div>
          )}
          <div className="row acts">
            <button
              type="button"
              className="btn s"
              disabled={submitting}
              onClick={() => setSuspendTarget(null)}
            >
              キャンセル
            </button>
            <button
              type="button"
              className="btn x"
              disabled={submitting}
              onClick={() => void handleSubmitSuspend()}
            >
              申請する
            </button>
          </div>
        </Dialog>
      )}
    </>
  );
}
