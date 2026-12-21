// sd31 管理者アカウント追加画面(権限は入力しない: ADR-0049)
import { useState } from "react";
import { requestAddAdmin } from "../api/admins";
import { ApiClientError } from "../api/client";
import { DoneBanner } from "../components/Banner";
import { countCodePoints } from "../utils/textLength";

const MAX_ADMIN_NAME_CHARS = 100;
const MAX_REQUEST_REASON_CHARS = 500;

type AdminAddPageProps = {
  /** 申請できたとき(画面は追加画面にとどまり、完了の帯を出す: P2-Admin-Add-Done) */
  onSuccess?: (message: string) => void;
  /** 以前の「戻る」ボタン用。デザインに無いので使わない(サイドナビで戻る) */
  onCancel?: () => void;
  onUnauthorized?: () => void;
};

type Submitted = { name: string; email: string };

export function AdminAddPage({ onSuccess, onUnauthorized }: AdminAddPageProps) {
  const [name, setName] = useState("");
  const [email, setEmail] = useState("");
  const [reason, setReason] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);
  const [submitted, setSubmitted] = useState<Submitted | null>(null);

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
    setSubmitted(null);
    try {
      await requestAddAdmin(trimmedName, trimmedEmail, trimmedReason);
      setSubmitted({ name: trimmedName, email: trimmedEmail });
      setName("");
      setEmail("");
      setReason("");
      onSuccess?.(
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
    <>
      <h1>管理者アカウント追加</h1>
      {submitted && (
        <DoneBanner title="追加を申請しました。承認をお待ちください" className="w560">
          {submitted.name}（{submitted.email}
          ）の追加を申請しました。申請者以外の管理者2名が承認すると、ログインできるようになります。承認の状況は「権限申請閲覧」で確認できます。
        </DoneBanner>
      )}
      <form
        onSubmit={handleSubmit}
        className="card"
        style={{ boxSizing: "border-box", width: 560, padding: 24, gap: 16 }}
        noValidate
      >
        <div className="fld">
          <div className="row sp">
            <label htmlFor="aa-name">名前</label>
            <span className="mut">
              {countCodePoints(name)} / {MAX_ADMIN_NAME_CHARS} 文字
            </span>
          </div>
          <input
            id="aa-name"
            className="in"
            type="text"
            value={name}
            onChange={(e) => setName(e.target.value)}
            disabled={submitting}
          />
        </div>
        <div className="fld">
          <label htmlFor="aa-mail">メールアドレス</label>
          <input
            id="aa-mail"
            className="in"
            type="email"
            value={email}
            onChange={(e) => setEmail(e.target.value)}
            disabled={submitting}
          />
        </div>
        <div className="fld">
          <div className="row sp">
            <label htmlFor="aa-why">
              申請理由<span className="rq">（必須）</span>
            </label>
            <span className="mut">
              {countCodePoints(reason)} / {MAX_REQUEST_REASON_CHARS} 文字
            </span>
          </div>
          <textarea
            id="aa-why"
            className="in ta"
            placeholder="例：学生課の担当者として、通報の確認とイベントの管理を行うため"
            value={reason}
            onChange={(e) => setReason(e.target.value)}
            disabled={submitting}
          />
        </div>
        <div className="mut">
          申請者以外の管理者2名が承認すると、このメールアドレスでログインできるようになります。
        </div>
        {error && (
          <div role="alert" className="t" style={{ color: "var(--danger-ink)" }}>
            {error}
          </div>
        )}
        <button
          type="submit"
          className="btn"
          style={{ alignSelf: "flex-start" }}
          disabled={submitting}
        >
          {submitting ? "申請中..." : "追加を申請する"}
        </button>
      </form>
    </>
  );
}
