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
import { formatLogTarget } from "../utils/logTarget";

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
                        {/* 名前が無いときはメールアドレスを 1 回だけ出す。2 行目に利用者の ID */}
                        {log.user_display_name
                          ? `${log.user_display_name}（${log.user_email}）`
                          : log.user_email}
                        <div className="mut">ID {log.user_id}</div>
                      </td>
                      <td>{log.operation_label}</td>
                      <td title={log.operation_detail ?? undefined}>
                        {formatLogTarget(log.target_type, log.target_id)}
                        <LogDetail detail={log.operation_detail} />
                      </td>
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
                      <td title={log.operation_detail ?? undefined}>
                        {adminLogTarget(log)}
                        <LogDetail detail={log.operation_detail} />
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

// 操作の詳しい内容(operation_detail)はデザインに無い。title だけだとキーボード・タッチ・読み上げで
// 読めないので、「対象」の下に薄い字で出す(セルの title にも残す)
function LogDetail({ detail }: { detail: string | null }) {
  if (!detail) return null;
  return <div className="mut">{detail}</div>;
}

// 管理者操作ログの対象。自分への操作(ログイン・ログアウト・プロフィールの編集)はデザインどおり「なし」
function adminLogTarget(log: AdminOperationLogEntry): string {
  if (log.target_type === "admin" && log.target_id === log.admin_id) return "なし";
  return formatLogTarget(log.target_type, log.target_id);
}
