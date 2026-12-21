// sd32 停止済みアカウント画面
import { useEffect, useState } from "react";
import { ApiClientError } from "../api/client";
import {
  fetchSuspendedUsers,
  unsuspendUser,
  type SuspendedUserAccount,
} from "../api/suspendedUsers";
import { DoneBanner, ErrorBanner } from "../components/Banner";
import { formatDateTime, formatDay } from "../utils/dateFormat";

type SuspendedUsersPageProps = {
  onUnauthorized?: () => void;
};

export function SuspendedUsersPage({ onUnauthorized }: SuspendedUsersPageProps) {
  const [accounts, setAccounts] = useState<SuspendedUserAccount[]>([]);
  const [loading, setLoading] = useState(true);
  const [busyId, setBusyId] = useState<number | null>(null);
  // 一覧の取得の失敗(表を隠す)と、停止解除の失敗(表は残して上に出す)を分ける
  const [loadError, setLoadError] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  // 増やすと一覧を取り直す(停止解除が 409 のとき。表は出したまま裏で取り直す)
  const [reloadTick, setReloadTick] = useState(0);

  useEffect(() => {
    let active = true;
    fetchSuspendedUsers().then(
      (list) => {
        if (!active) return;
        setAccounts(list);
        setLoadError(null);
        setLoading(false);
      },
      (e: unknown) => {
        if (!active) return;
        if (e instanceof ApiClientError && e.status === 401) {
          onUnauthorized?.();
          return;
        }
        setLoadError(e instanceof Error ? e.message : "停止済みアカウントの取得に失敗しました。");
        setLoading(false);
      },
    );
    return () => {
      active = false;
    };
  }, [onUnauthorized, reloadTick]);

  async function handleUnsuspend(account: SuspendedUserAccount) {
    setBusyId(account.user_id);
    setActionError(null);
    setNotice(null);
    try {
      await unsuspendUser(account.user_id);
      setAccounts((prev) => prev.filter((a) => a.user_id !== account.user_id));
      setNotice(`${account.display_name ?? account.email} の利用停止を解除しました。`);
    } catch (e: unknown) {
      if (e instanceof ApiClientError && e.status === 401) {
        onUnauthorized?.();
        return;
      }
      setActionError(e instanceof Error ? e.message : "停止解除に失敗しました。");
      // 409 = ほかの管理者が先に解除した等。手元の一覧が古いので取り直す
      if (e instanceof ApiClientError && e.status === 409) {
        setReloadTick((t) => t + 1);
      }
    } finally {
      setBusyId(null);
    }
  }

  return (
    <>
      <h1>停止済みアカウント</h1>
      {notice && <DoneBanner>{notice}</DoneBanner>}
      {loadError && <ErrorBanner>{loadError}</ErrorBanner>}
      {actionError && <ErrorBanner>{actionError}</ErrorBanner>}
      {loading && <p className="loading">読み込み中...</p>}

      {!loading && !loadError && (
        <div className="card">
          <table>
            <thead>
              <tr>
                <th>アカウント</th>
                <th>停止理由</th>
                <th>停止日</th>
                <th></th>
              </tr>
            </thead>
            <tbody>
              {accounts.length === 0 ? (
                <tr>
                  <td colSpan={4} className="empty">
                    停止済みのアカウントはありません。
                  </td>
                </tr>
              ) : (
                accounts.map((acc) => (
                  <tr key={acc.user_id}>
                    <td>
                      <span>{acc.display_name ?? "（表示名なし）"}</span>
                      <span>（{acc.email}）</span>
                    </td>
                    <td>{acc.suspend_reason}</td>
                    <td className="nw" title={formatDateTime(acc.suspended_at)}>
                      {formatDay(acc.suspended_at)}
                    </td>
                    <td>
                      <button
                        type="button"
                        className="btn s m"
                        disabled={busyId === acc.user_id}
                        onClick={() => void handleUnsuspend(acc)}
                      >
                        {busyId === acc.user_id ? "解除中..." : "停止解除"}
                      </button>
                    </td>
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
