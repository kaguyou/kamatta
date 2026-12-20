// sd31 管理者アカウント追加画面(権限は入力しない: ADR-0049)
import { useState } from "react";
import { requestAddAdmin } from "../api/admins";
import { ApiClientError } from "../api/client";
import { countCodePoints } from "../utils/textLength";

const MAX_ADMIN_NAME_CHARS = 100;
const MAX_REQUEST_REASON_CHARS = 500;

type AdminAddPageProps = {
  onSuccess: (message: string) => void;
  onCancel: () => void;
  onUnauthorized?: () => void;
};

export function AdminAddPage({ onSuccess, onCancel, onUnauthorized }: AdminAddPageProps) {
  const [name, setName] = useState("");
  const [email, setEmail] = useState("");
  const [reason, setReason] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);

  async function handleSubmit(e: React.FormEvent<HTMLFormElement>) {
    e.preventDefault();
    const trimmedName = name.trim();
    const trimmedEmail = email.trim().toLowerCase();
    const trimmedReason = reason.trim();

    if (!trimmedName || !trimmedEmail || !trimmedReason) {
      setError("名前・メールアドレス・申請理由をすべて入力してください。");
      return;
    }
    if (countCodePoints(trimmedName) > MAX_ADMIN_NAME_CHARS) {
      setError(`名前は ${MAX_ADMIN_NAME_CHARS} 文字以内で入力してください。`);
      return;
    }
    if (!trimmedEmail.endsWith("@g.neec.ac.jp") || trimmedEmail.startsWith("@")) {
      setError("メールアドレスは @g.neec.ac.jp の学内アカウントを入力してください。");
      return;
    }
    if (countCodePoints(trimmedReason) > MAX_REQUEST_REASON_CHARS) {
      setError(`申請理由は ${MAX_REQUEST_REASON_CHARS} 文字以内で入力してください。`);
      return;
    }

    setSubmitting(true);
    setError(null);
    try {
      await requestAddAdmin(trimmedName, trimmedEmail, trimmedReason);
      onSuccess(
        `${trimmedName} (${trimmedEmail}) の追加を申請しました。他の管理者 2 名の承認後にすぐ追加されます。`,
      );
    } catch (err: unknown) {
      if (err instanceof ApiClientError) {
        if (err.status === 401) {
          onUnauthorized?.();
          return;
        }
        if (err.status === 409) {
          setError("すでに管理者として登録されています。");
          return;
        }
        setError(err.message);
      } else {
        setError("追加申請に失敗しました。");
      }
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <section>
      <h2>管理者アカウント追加</h2>
      <p className="muted">
        追加は権限申請として登録され、他の管理者 2 名が承認した時点で自動的に追加されます。
      </p>
      <form onSubmit={handleSubmit} className="card stack-form narrow-form" noValidate>
        <div>
          <label>
            名前
            <input
              type="text"
              value={name}
              onChange={(e) => setName(e.target.value)}
              disabled={submitting}
            />
          </label>
          <span className="muted">
            {countCodePoints(name)} / {MAX_ADMIN_NAME_CHARS} 文字
          </span>
        </div>
        <label>
          メールアドレス (@g.neec.ac.jp)
          <input
            type="email"
            value={email}
            onChange={(e) => setEmail(e.target.value)}
            disabled={submitting}
            placeholder="example@g.neec.ac.jp"
          />
        </label>
        <div>
          <label>
            申請理由
            <textarea
              rows={4}
              value={reason}
              onChange={(e) => setReason(e.target.value)}
              disabled={submitting}
            />
          </label>
          <span className="muted">
            {countCodePoints(reason)} / {MAX_REQUEST_REASON_CHARS} 文字
          </span>
        </div>
        {error && (
          <p role="alert" className="alert-error">
            {error}
          </p>
        )}
        <div className="button-row">
          <button type="submit" className="btn-primary" disabled={submitting}>
            {submitting ? "申請中..." : "追加を申請する"}
          </button>
          <button type="button" className="btn-secondary" onClick={onCancel} disabled={submitting}>
            戻る
          </button>
        </div>
      </form>
    </section>
  );
}
