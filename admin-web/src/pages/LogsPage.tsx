// sd29 ログ閲覧画面
import { useEffect, useState } from "react";
import { ApiClientError } from "../api/client";
import {
  fetchAdminLogs,
  fetchUserLogs,
  type AdminOperationLogEntry,
  type UserOperationLogEntry,
} from "../api/logs";
import { ErrorBanner } from "../components/Banner";
import { formatDateTime } from "../utils/dateFormat";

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
    <>
      <h1>ログ閲覧</h1>
      <div className="row" role="tablist" aria-label="ログの種類">
        <button
          type="button"
          role="tab"
          aria-selected={tab === "users"}
          className={tab === "users" ? "btn m" : "btn s m"}
          onClick={() => selectTab("users")}
        >
          ユーザーログ
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === "admins"}
          className={tab === "admins" ? "btn m" : "btn s m"}
          onClick={() => selectTab("admins")}
        >
          管理者ログ
        </button>
      </div>

      {error && <ErrorBanner>{error}</ErrorBanner>}
      {loading && <p className="loading">読み込み中...</p>}

      {!loading && !error && (
        <div className="card">
          <table className="logs">
            <thead>
              <tr>
                <th>日時</th>
                <th>{tab === "users" ? "ユーザー" : "管理者"}</th>
                <th>操作</th>
                <th>対象</th>
              </tr>
            </thead>
            <tbody>
              {tab === "users" &&
                (userLogs.length === 0 ? (
                  <EmptyRow text="ユーザー操作ログはありません。" />
                ) : (
                  userLogs.map((log) => (
                    <tr key={log.log_id}>
                      <td>{formatDateTime(log.logged_at)}</td>
                      <td>
                        {log.user_display_name ?? log.user_email}（{log.user_email}）
                      </td>
                      <td>{log.operation_label}</td>
                      <td>{log.operation_detail ?? "なし"}</td>
                    </tr>
                  ))
                ))}
              {tab === "admins" &&
                (adminLogs.length === 0 ? (
                  <EmptyRow text="管理者操作ログはありません。" />
                ) : (
                  adminLogs.map((log) => (
                    <tr key={log.log_id}>
                      <td>{formatDateTime(log.logged_at)}</td>
                      <td>{log.admin_name}</td>
                      <td>{log.operation_label}</td>
                      <td>
                        <div>{adminLogTarget(log)}</div>
                        {log.operation_detail && <div className="mut">{log.operation_detail}</div>}
                      </td>
                    </tr>
                  ))
                ))}
            </tbody>
          </table>
        </div>
      )}
    </>
  );
}

function EmptyRow({ text }: { text: string }) {
  return (
    <tr>
      <td colSpan={4} className="empty">
        {text}
      </td>
    </tr>
  );
}

// 管理者操作ログの対象(docs/design-docs/admin-operation-log-targets.md)をデザインの「投稿 #1031」の形で書く。
// 自分への操作(ログイン・ログアウト・プロフィールの編集)はデザインどおり「なし」
const TARGET_LABELS: Record<string, string> = {
  admin: "管理者",
  permission_request: "権限申請",
  user: "アカウント",
  report: "通報",
  post: "投稿",
  event: "イベント",
  facility_use_plan: "施設利用予定",
};

function adminLogTarget(log: AdminOperationLogEntry): string {
  if (log.target_type === "admin" && log.target_id === log.admin_id) return "なし";
  const label = TARGET_LABELS[log.target_type] ?? log.target_type;
  return `${label} #${log.target_id}`;
}
