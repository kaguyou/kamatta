// sd33 権限申請閲覧画面(2名承認で自動実行、権限区分なし: ADR-0049)
import { useEffect, useState } from "react";
import { ApiClientError } from "../api/client";
import {
  approvePermissionRequest,
  fetchPermissionRequests,
  type PermissionRequestItem,
  type RequestScope,
  type RequestStatusFilter,
} from "../api/permissionRequests";
import { formatDateTime } from "../routes";

type PermissionRequestsPageProps = {
  onUnauthorized?: () => void;
};

export function PermissionRequestsPage({ onUnauthorized }: PermissionRequestsPageProps) {
  const [scope, setScope] = useState<RequestScope>("others");
  const [statusFilter, setStatusFilter] = useState<RequestStatusFilter>("all");
  const [requests, setRequests] = useState<PermissionRequestItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [busyId, setBusyId] = useState<number | null>(null);
  // 一覧の取得の失敗(表を隠す)と、承認の失敗(表は残して上に出す)を分ける
  const [loadError, setLoadError] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  // 増やすと一覧を取り直す(承認が 409 のとき。表は出したまま裏で取り直す)
  const [reloadTick, setReloadTick] = useState(0);

  function selectScope(next: RequestScope) {
    if (next === scope) return;
    setScope(next);
    setLoading(true);
    setLoadError(null);
    setActionError(null);
  }

  useEffect(() => {
    let active = true;

    fetchPermissionRequests(scope, "all").then(
      (list) => {
        if (!active) return;
        setRequests(list);
        setLoadError(null);
        setLoading(false);
      },
      (e: unknown) => {
        if (!active) return;
        if (e instanceof ApiClientError && e.status === 401) {
          onUnauthorized?.();
          return;
        }
        setLoadError(e instanceof Error ? e.message : "申請一覧の取得に失敗しました。");
        setLoading(false);
      },
    );

    return () => {
      active = false;
    };
  }, [scope, onUnauthorized, reloadTick]);

  async function handleApprove(item: PermissionRequestItem) {
    setBusyId(item.request_id);
    setActionError(null);
    setNotice(null);
    try {
      const outcome = await approvePermissionRequest(item.request_id);
      setRequests((prev) =>
        prev.map((r) =>
          r.request_id === item.request_id
            ? {
                ...r,
                approval_count: outcome.approval_count,
                request_status: outcome.request_status,
                approved_by_me: true,
              }
            : r,
        ),
      );
      setNotice(
        outcome.executed
          ? `申請 #${item.request_id} を承認し、2 名の承認が揃ったため操作を実行しました。`
          : `申請 #${item.request_id} を承認しました (${outcome.approval_count}/2)。`,
      );
    } catch (e: unknown) {
      if (e instanceof ApiClientError && e.status === 401) {
        onUnauthorized?.();
        return;
      }
      setActionError(e instanceof Error ? e.message : "承認に失敗しました。");
      // 409 = ほかの管理者が先に承認して実行済みになった等。手元の一覧が古いので取り直す
      if (e instanceof ApiClientError && e.status === 409) {
        setReloadTick((t) => t + 1);
      }
    } finally {
      setBusyId(null);
    }
  }

  const visibleRequests = requests.filter((r) => {
    if (statusFilter === "pending") return r.request_status === "pending";
    if (statusFilter === "executed") return r.request_status === "executed";
    return true;
  });

  return (
    <section>
      <h2>権限申請閲覧</h2>
      <div className="tab-bar" role="tablist" aria-label="申請の表示対象">
        <button
          type="button"
          role="tab"
          aria-selected={scope === "others"}
          className={scope === "others" ? "tab-button active" : "tab-button"}
          onClick={() => selectScope("others")}
        >
          他の管理者の申請
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={scope === "mine"}
          className={scope === "mine" ? "tab-button active" : "tab-button"}
          onClick={() => selectScope("mine")}
        >
          自分の申請
        </button>
      </div>

      <div className="filter-bar" role="group" aria-label="ステータス絞り込み">
        {(
          [
            { value: "all", label: "すべて" },
            { value: "pending", label: "承認待ちのみ" },
            { value: "executed", label: "承認済みのみ" },
          ] as const
        ).map((opt) => (
          <button
            key={opt.value}
            type="button"
            className={statusFilter === opt.value ? "btn-primary" : "btn-secondary"}
            aria-pressed={statusFilter === opt.value}
            onClick={() => setStatusFilter(opt.value)}
          >
            {opt.label}
          </button>
        ))}
      </div>

      {notice && (
        <p role="status" className="alert-info">
          {notice}
        </p>
      )}
      {loadError && (
        <p role="alert" className="alert-error">
          {loadError}
        </p>
      )}
      {actionError && (
        <p role="alert" className="alert-error">
          {actionError}
        </p>
      )}
      {loading && <p>読み込み中...</p>}

      {!loading && !loadError && (
        <table className="data-table">
          <thead>
            <tr>
              <th>申請日時</th>
              <th>申請者</th>
              <th>対象操作</th>
              <th>対象</th>
              <th>申請理由</th>
              <th>承認数</th>
              <th>ステータス</th>
              {scope === "others" && <th>あなたの承認</th>}
            </tr>
          </thead>
          <tbody>
            {visibleRequests.length === 0 ? (
              <tr>
                <td colSpan={scope === "others" ? 8 : 7} className="empty-cell">
                  対象の申請はありません。
                </td>
              </tr>
            ) : (
              visibleRequests.map((req) => (
                <tr key={req.request_id}>
                  <td>{formatDateTime(req.requested_at)}</td>
                  <td>{req.requester_name}</td>
                  <td>
                    {req.requested_operation === "add_admin"
                      ? "管理者アカウント追加"
                      : "管理者アカウント停止"}
                  </td>
                  <td>{req.target_detail}</td>
                  <td>{req.request_reason}</td>
                  <td>{req.approval_count} / 2</td>
                  <td>
                    {req.request_status === "pending" ? (
                      <span className="badge badge-pending">承認待ち</span>
                    ) : (
                      <span className="badge badge-executed">実行済み</span>
                    )}
                  </td>
                  {scope === "others" && (
                    <td>
                      {req.approved_by_me ? (
                        <span>承認済み</span>
                      ) : req.request_status === "pending" ? (
                        <button
                          type="button"
                          className="btn-primary"
                          disabled={busyId === req.request_id}
                          onClick={() => void handleApprove(req)}
                        >
                          {busyId === req.request_id ? "承認中..." : "承認する"}
                        </button>
                      ) : (
                        <span>—</span>
                      )}
                    </td>
                  )}
                </tr>
              ))
            )}
          </tbody>
        </table>
      )}
    </section>
  );
}
