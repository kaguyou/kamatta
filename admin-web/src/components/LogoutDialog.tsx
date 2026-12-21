// sd34-10〜15 ログアウトの確認(P2-Admin-Logout-Confirm)
import { useState } from "react";
import { adminLogout } from "../api/auth";
import { ApiClientError, clearStoredToken } from "../api/client";
import { Dialog } from "./Dialog";

type LogoutDialogProps = {
  onCancel: () => void;
  onLoggedOut: () => void;
};

export function LogoutDialog({ onCancel, onLoggedOut }: LogoutDialogProps) {
  const [loggingOut, setLoggingOut] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // sd34-11〜15: 自動ログイントークンを消してログイン画面へ戻る(401 は消えたものとして扱う)
  async function handleConfirm() {
    setLoggingOut(true);
    setError(null);
    try {
      await adminLogout();
    } catch (e: unknown) {
      if (!(e instanceof ApiClientError && e.status === 401)) {
        setError(e instanceof Error ? e.message : "ログアウトに失敗しました。");
        setLoggingOut(false);
        return;
      }
    }
    clearStoredToken();
    onLoggedOut();
  }

  return (
    <Dialog title="ログアウトしますか？" size="sm" onClose={loggingOut ? undefined : onCancel}>
      <div className="t" style={{ color: "var(--sub)" }}>
        管理画面を使うには、もう一度ログインが必要になります。
      </div>
      {error && (
        <div className="t" role="alert" style={{ color: "var(--danger-ink)" }}>
          {error}
        </div>
      )}
      <div className="row acts">
        <button type="button" className="btn s" disabled={loggingOut} onClick={onCancel}>
          キャンセル
        </button>
        <button
          type="button"
          className="btn"
          disabled={loggingOut}
          onClick={() => void handleConfirm()}
        >
          ログアウト
        </button>
      </div>
    </Dialog>
  );
}
