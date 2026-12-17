// sd25 通報対象閲覧画面
import { useEffect, useState } from "react";
import { ApiClientError } from "../api/client";
import {
  fetchReports,
  targetTypeLabel,
  type ReportDashboardCounts,
  type ReportListItem,
  type ReportStatusFilter,
} from "../api/reports";
import { formatDateTime } from "../routes";

type ReportsPageProps = {
  onSelectReport: (reportId: number) => void;
  onUnauthorized?: () => void;
};

export function ReportsPage({ onSelectReport, onUnauthorized }: ReportsPageProps) {
  const [statusFilter, setStatusFilter] = useState<ReportStatusFilter>("all");
  const [counts, setCounts] = useState<ReportDashboardCounts | null>(null);
  const [reports, setReports] = useState<ReportListItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);

  // 取り直しの読み込み中表示は、条件を変えたときに出す(effect の中で setState しない)
  function selectStatus(next: ReportStatusFilter) {
    if (next === statusFilter) return;
    setStatusFilter(next);
    setLoading(true);
  }

  useEffect(() => {
    let active = true;
    fetchReports(statusFilter).then(
      (data) => {
        if (!active) return;
        setCounts(data.counts);
        setReports(data.reports);
        setLoadError(null);
        setLoading(false);
      },
      (e: unknown) => {
        if (!active) return;
        if (e instanceof ApiClientError && e.status === 401) {
          onUnauthorized?.();
          return;
        }
        setLoadError(e instanceof Error ? e.message : "通報一覧の取得に失敗しました。");
        setLoading(false);
      },
    );
    return () => {
      active = false;
    };
  }, [statusFilter, onUnauthorized]);

  return (
    <section>
      <h2>通報対象閲覧</h2>

      {counts && (
        <div className="summary-grid" aria-label="管理ダッシュボード件数">
          <div className="card summary-card">
            <span className="muted">未対応の通報</span>
            <strong className="summary-value">{counts.pending_reports} 件</strong>
          </div>
          <div className="card summary-card">
            <span className="muted">停止済みアカウント</span>
            <strong className="summary-value">{counts.suspended_users} 件</strong>
          </div>
          <div className="card summary-card">
            <span className="muted">承認待ちの権限申請</span>
            <strong className="summary-value">{counts.pending_permission_requests} 件</strong>
          </div>
        </div>
      )}

      <div className="tab-bar" role="tablist" aria-label="通報の状態フィルタ">
        {(
          [
            { key: "all", label: "すべて（未対応優先）" },
            { key: "pending", label: "未対応のみ" },
            { key: "resolved", label: "対応済みのみ" },
          ] as const
        ).map((tab) => (
          <button
            key={tab.key}
            type="button"
            role="tab"
            aria-selected={statusFilter === tab.key}
            className={statusFilter === tab.key ? "tab-button active" : "tab-button"}
            onClick={() => selectStatus(tab.key)}
          >
            {tab.label}
          </button>
        ))}
      </div>

      {loadError && (
        <p role="alert" className="alert-error">
          {loadError}
        </p>
      )}
      {loading && <p>読み込み中...</p>}

      {!loading && !loadError && (
        <table className="data-table">
          <thead>
            <tr>
              <th>ID</th>
              <th>種別</th>
              <th>対象の概要</th>
              <th>通報理由</th>
              <th>通報日時</th>
              <th>状態</th>
              <th>操作</th>
            </tr>
          </thead>
          <tbody>
            {reports.length === 0 ? (
              <tr>
                <td colSpan={7} className="empty-cell">
                  該当する通報はありません。
                </td>
              </tr>
            ) : (
              reports.map((report) => (
                <tr key={report.report_id}>
                  <td>#{report.report_id}</td>
                  <td>
                    <span className="badge badge-self">{targetTypeLabel(report.target_type)}</span>
                  </td>
                  <td>
                    <div>{report.target_summary || "（内容なし）"}</div>
                    <span className="muted">
                      対象ユーザー:{" "}
                      {report.target_user_display_name ?? `ID:${report.target_user_id}`}
                    </span>
                  </td>
                  <td>
                    <div>{report.reason_label}</div>
                    {report.detail && <span className="muted">{report.detail}</span>}
                  </td>
                  <td>{formatDateTime(report.reported_at)}</td>
                  <td>
                    <span
                      className={
                        report.status === "pending" ? "badge badge-pending" : "badge badge-executed"
                      }
                    >
                      {report.status === "pending" ? "未対応" : "対応済み"}
                    </span>
                    {report.action_detail && <div className="muted">{report.action_detail}</div>}
                  </td>
                  <td>
                    <button
                      type="button"
                      className="btn-primary"
                      onClick={() => onSelectReport(report.report_id)}
                    >
                      詳細
                    </button>
                  </td>
                </tr>
              ))
            )}
          </tbody>
        </table>
      )}
    </section>
  );
}
