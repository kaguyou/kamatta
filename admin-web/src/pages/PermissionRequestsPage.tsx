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
import { DoneBanner, ErrorBanner } from "../components/Banner";
import { formatDateTime } from "../utils/dateFormat";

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

  // 「他の管理者の申請」タブの数: 自分がまだ承認していない承認待ち(デザインの .ct2)
  const awaitingMyApproval =
    scope === "others"
      ? requests.filter((r) => r.request_status === "pending" && !r.approved_by_me).length
      : null;
  const columnCount = scope === "others" ? 8 : 6;

  return (
    <>
      <h1>権限申請閲覧</h1>
      <p className="lead">
        管理者アカウントの作成・停止は、1人の管理者だけでは実行できません。申請に対して、申請者以外の管理者2名が承認すると、申請した操作が自動で実行されます。
      </p>
      <div className="tb" role="tablist" aria-label="申請の表示対象">
        <button
          type="button"
          role="tab"
          aria-selected={scope === "others"}
          className={scope === "others" ? "on" : undefined}
          onClick={() => selectScope("others")}
        >
          他の管理者の申請
          {awaitingMyApproval != null && awaitingMyApproval > 0 && (
            <span className="ct2">{awaitingMyApproval}</span>
          )}
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={scope === "mine"}
          className={scope === "mine" ? "on" : undefined}
          onClick={() => selectScope("mine")}
        >
          自分の申請
        </button>
      </div>

      <div className="fl" role="group" aria-label="ステータス絞り込み">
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
            className={statusFilter === opt.value ? "on" : undefined}
            aria-pressed={statusFilter === opt.value}
            onClick={() => setStatusFilter(opt.value)}
          >
            {opt.label}
          </button>
        ))}
        {scope === "others" && <span>自分の申請はここには表示されません</span>}
      </div>

      {notice && <DoneBanner>{notice}</DoneBanner>}
      {loadError && <ErrorBanner>{loadError}</ErrorBanner>}
      {actionError && <ErrorBanner>{actionError}</ErrorBanner>}
      {loading && <p className="loading">読み込み中...</p>}

      {!loading && !loadError && (
        <div className="card tbl">
          <table className="reqs">
            <thead>
              <tr>
                <th>申請者</th>
                <th>対象操作</th>
                <th>申請理由</th>
                <th>申請日時</th>
                <th>承認数</th>
                <th>ステータス</th>
                {scope === "others" && <th>あなたの承認</th>}
                {scope === "others" && <th></th>}
              </tr>
            </thead>
            <tbody>
              {visibleRequests.length === 0 ? (
                <tr>
                  <td colSpan={columnCount} className="empty">
                    対象の申請はありません。
                  </td>
                </tr>
              ) : (
                visibleRequests.map((req) => (
                  <tr key={req.request_id}>
                    <td className="nw">{req.requester_name}</td>
                    <td className="op">
                      {req.requested_operation === "add_admin"
                        ? "管理者アカウント作成"
                        : "管理者アカウント停止"}
                      <div className="mut tgt">{req.target_detail}</div>
                    </td>
                    <td className="rs">{req.request_reason}</td>
                    <td className="tm">{formatDateTime(req.requested_at)}</td>
                    <td>
                      <div className="ap" aria-label={`承認 ${req.approval_count} / 2`}>
                        <i className={req.approval_count >= 1 ? "f" : undefined} />
                        <i className={req.approval_count >= 2 ? "f" : undefined} />
                        <b>{req.approval_count}/2</b>
                      </div>
                    </td>
                    <td>
                      {req.request_status === "pending" ? (
                        <span className="pl w">承認待ち</span>
                      ) : (
                        <span className="pl d">承認済み</span>
                      )}
                    </td>
                    {scope === "others" && (
                      <td>
                        <span className={req.approved_by_me ? "me y" : "me"}>
                          {req.approved_by_me ? "承認済み" : "未承認"}
                        </span>
                      </td>
                    )}
                    {scope === "others" && (
                      <td>
                        <button
                          type="button"
                          className="btn m"
                          style={{ minWidth: 88 }}
                          disabled={
                            req.approved_by_me ||
                            req.request_status !== "pending" ||
                            busyId === req.request_id
                          }
                          onClick={() => void handleApprove(req)}
                        >
                          {busyId === req.request_id ? "承認中..." : "承認する"}
                        </button>
                      </td>
                    )}
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>
      )}
    </>
  );
}
