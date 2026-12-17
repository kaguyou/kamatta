// sd30 管理者一覧画面(権限は表示しない: ADR-0049)
import { useEffect, useState } from "react";
import { fetchAdmins, requestSuspendAdmin, type AdminListItem } from "../api/admins";
import { ApiClientError } from "../api/client";
import { formatDateTime } from "../routes";

type AdminListPageProps = {
  flashMessage?: string | null;
  onNavigateAdd: () => void;
  onUnauthorized?: () => void;
};

export function AdminListPage({ flashMessage, onNavigateAdd, onUnauthorized }: AdminListPageProps) {
  const [admins, setAdmins] = useState<AdminListItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const displayNotice = notice ?? flashMessage ?? null;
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

  async function handleSubmitSuspend(e: React.FormEvent<HTMLFormElement>) {
    e.preventDefault();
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
    <section>
      <div className="section-header">
        <h2>管理者一覧</h2>
        <button type="button" className="btn-primary" onClick={onNavigateAdd}>
          管理者を追加
        </button>
      </div>

      {displayNotice && (
        <p role="status" className="alert-info">
          {displayNotice}
        </p>
      )}
      {error && (
        <p role="alert" className="alert-error">
          {error}
        </p>
      )}
      {loading && <p>読み込み中...</p>}

      {!loading && !error && (
        <table className="data-table">
          <thead>
            <tr>
              <th>名前</th>
              <th>メールアドレス</th>
              <th>状態</th>
              <th>最終ログイン</th>
              <th>操作</th>
            </tr>
          </thead>
          <tbody>
            {admins.map((admin) => (
              <tr key={admin.admin_id}>
                <td>
                  {admin.admin_name}{" "}
                  {admin.is_self && <span className="badge badge-self">自分</span>}{" "}
                  {admin.has_pending_suspend_request && (
                    <span className="badge badge-pending">停止申請中</span>
                  )}
                </td>
                <td>{admin.admin_email}</td>
                <td>{admin.admin_status === "active" ? "利用中" : "停止中"}</td>
                <td>{formatDateTime(admin.last_login_at)}</td>
                <td className="actions-cell">
                  <button
                    type="button"
                    className="btn-secondary"
                    onClick={() => setDetailAdmin(admin)}
                  >
                    詳細
                  </button>
                  {!admin.is_self &&
                    admin.admin_status === "active" &&
                    !admin.has_pending_suspend_request && (
                      <button
                        type="button"
                        className="btn-danger"
                        onClick={() => {
                          setSuspendTarget(admin);
                          setReason("");
                          setReasonError(null);
                        }}
                      >
                        停止申請
                      </button>
                    )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}

      {detailAdmin && (
        <div className="modal-backdrop" role="dialog" aria-label="管理者の詳細">
          <div className="card modal-card">
            <h3>管理者の詳細</h3>
            <dl className="detail-list">
              <dt>管理者ID</dt>
              <dd>{detailAdmin.admin_id}</dd>
              <dt>名前</dt>
              <dd>{detailAdmin.admin_name}</dd>
              <dt>メールアドレス</dt>
              <dd>{detailAdmin.admin_email}</dd>
              <dt>状態</dt>
              <dd>{detailAdmin.admin_status === "active" ? "利用中" : "停止中"}</dd>
              <dt>登録日時</dt>
              <dd>{formatDateTime(detailAdmin.created_at)}</dd>
              <dt>最終ログイン</dt>
              <dd>{formatDateTime(detailAdmin.last_login_at)}</dd>
            </dl>
            <button type="button" className="btn-secondary" onClick={() => setDetailAdmin(null)}>
              閉じる
            </button>
          </div>
        </div>
      )}

      {suspendTarget && (
        <div className="modal-backdrop" role="dialog" aria-label="管理者停止申請">
          <div className="card modal-card">
            <h3>{suspendTarget.admin_name} の停止を申請</h3>
            <form onSubmit={handleSubmitSuspend} className="stack-form">
              <label>
                申請理由
                <textarea
                  rows={4}
                  value={reason}
                  onChange={(e) => setReason(e.target.value)}
                  disabled={submitting}
                  placeholder="停止する理由を入力してください"
                />
              </label>
              {reasonError && (
                <p role="alert" className="alert-error">
                  {reasonError}
                </p>
              )}
              <div className="button-row">
                <button type="submit" className="btn-danger" disabled={submitting}>
                  {submitting ? "申請中..." : "申請する"}
                </button>
                <button
                  type="button"
                  className="btn-secondary"
                  disabled={submitting}
                  onClick={() => setSuspendTarget(null)}
                >
                  キャンセル
                </button>
              </div>
            </form>
          </div>
        </div>
      )}
    </section>
  );
}
