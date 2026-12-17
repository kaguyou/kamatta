// sd29 ログ閲覧画面
import { useEffect, useState } from "react";
import { ApiClientError } from "../api/client";
import {
  fetchAdminLogs,
  fetchUserLogs,
  type AdminOperationLogEntry,
  type UserOperationLogEntry,
} from "../api/logs";
import { formatDateTime } from "../routes";

type LogTab = "users" | "admins";

type LogsPageProps = {
  onUnauthorized?: () => void;
};

export function LogsPage({ onUnauthorized }: LogsPageProps) {
  const [tab, setTab] = useState<LogTab>("users");
  const [userLogs, setUserLogs] = useState<UserOperationLogEntry[]>([]);
  const [adminLogs, setAdminLogs] = useState<AdminOperationLogEntry[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  function selectTab(next: LogTab) {
    if (next === tab) return;
    setTab(next);
    setLoading(true);
    setError(null);
  }

  useEffect(() => {
    let active = true;

    const req = tab === "users" ? fetchUserLogs() : fetchAdminLogs();
    req.then(
      (rows) => {
        if (!active) return;
        if (tab === "users") {
          setUserLogs(rows as UserOperationLogEntry[]);
        } else {
          setAdminLogs(rows as AdminOperationLogEntry[]);
        }
        setLoading(false);
      },
      (e: unknown) => {
        if (!active) return;
        if (e instanceof ApiClientError && e.status === 401) {
          onUnauthorized?.();
          return;
        }
        setError(e instanceof Error ? e.message : "ログの取得に失敗しました。");
        setLoading(false);
      },
    );

    return () => {
      active = false;
    };
  }, [tab, onUnauthorized]);

  return (
    <section>
      <h2>ログ閲覧</h2>
      <div className="tab-bar" role="tablist" aria-label="ログ種別">
        <button
          type="button"
          role="tab"
          aria-selected={tab === "users"}
          className={tab === "users" ? "tab-button active" : "tab-button"}
          onClick={() => selectTab("users")}
        >
          ユーザーログ
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === "admins"}
          className={tab === "admins" ? "tab-button active" : "tab-button"}
          onClick={() => selectTab("admins")}
        >
          管理者ログ
        </button>
      </div>

      {error && (
        <p role="alert" className="alert-error">
          {error}
        </p>
      )}
      {loading && <p>読み込み中...</p>}

      {!loading && !error && tab === "users" && (
        <table className="data-table">
          <thead>
            <tr>
              <th>日時</th>
              <th>ユーザー</th>
              <th>操作</th>
              <th>詳細</th>
            </tr>
          </thead>
          <tbody>
            {userLogs.length === 0 ? (
              <tr>
                <td colSpan={4} className="empty-cell">
                  ユーザー操作ログはありません。
                </td>
              </tr>
            ) : (
              userLogs.map((log) => (
                <tr key={log.log_id}>
                  <td>{formatDateTime(log.logged_at)}</td>
                  <td>
                    {log.user_display_name ?? log.user_email} (ID: {log.user_id})
                  </td>
                  <td>{log.operation_label}</td>
                  <td>{log.operation_detail ?? "—"}</td>
                </tr>
              ))
            )}
          </tbody>
        </table>
      )}

      {!loading && !error && tab === "admins" && (
        <table className="data-table">
          <thead>
            <tr>
              <th>日時</th>
              <th>管理者</th>
              <th>操作</th>
              <th>対象</th>
              <th>詳細</th>
            </tr>
          </thead>
          <tbody>
            {adminLogs.length === 0 ? (
              <tr>
                <td colSpan={5} className="empty-cell">
                  管理者操作ログはありません。
                </td>
              </tr>
            ) : (
              adminLogs.map((log) => (
                <tr key={log.log_id}>
                  <td>{formatDateTime(log.logged_at)}</td>
                  <td>
                    {log.admin_name} ({log.admin_email})
                  </td>
                  <td>{log.operation_label}</td>
                  <td>
                    {log.target_type} #{log.target_id}
                  </td>
                  <td>{log.operation_detail ?? "—"}</td>
                </tr>
              ))
            )}
          </tbody>
        </table>
      )}
    </section>
  );
}
