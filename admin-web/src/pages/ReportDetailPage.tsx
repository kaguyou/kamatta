// sd26 通報詳細画面
import { useEffect, useState } from "react";
import { deleteEventByAdmin } from "../api/adminEvents";
import { ApiClientError, resolveAdminMediaUrl } from "../api/client";
import {
  closeReport,
  deletePostByAdmin,
  fetchReportDetail,
  resolveReport,
  suspendUserFromReport,
  targetTypeLabel,
  userStateLabel,
  type ReportDetail,
  type ReportTargetType,
} from "../api/reports";
import { DoneBanner, ErrorBanner } from "../components/Banner";
import { Dialog } from "../components/Dialog";
import { KeyValue } from "../components/KeyValue";
import { formatDateTime, formatEventPeriod } from "../utils/dateFormat";

const MAX_SUSPEND_REASON_CHARS = 500;

type ReportDetailPageProps = {
  reportId: number;
  onBack: () => void;
  onUnauthorized?: () => void;
};

export function ReportDetailPage({ reportId, onBack, onUnauthorized }: ReportDetailPageProps) {
  const [detail, setDetail] = useState<ReportDetail | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [busyAction, setBusyAction] = useState<string | null>(null);
  const [suspendReason, setSuspendReason] = useState("");
  const [suspendOpen, setSuspendOpen] = useState(false);
  const [reloadTick, setReloadTick] = useState(0);
  // この画面で管理者が sd41 / sd40 で消した通報ID(開いた時点で本人が消していた対象と区別する)
  const [deletedByAdminReportId, setDeletedByAdminReportId] = useState<number | null>(null);
  const deletedByAdmin = deletedByAdminReportId === reportId;

  useEffect(() => {
    let active = true;
    fetchReportDetail(reportId).then(
      (data) => {
        if (!active) return;
        setDetail(data);
        setSuspendReason((prev) => (prev.trim().length > 0 ? prev : data.reason_label));
        setLoadError(null);
        setLoading(false);
      },
      (e: unknown) => {
        if (!active) return;
        if (e instanceof ApiClientError && e.status === 401) {
          onUnauthorized?.();
          return;
        }
        setLoadError(e instanceof Error ? e.message : "通報詳細の取得に失敗しました。");
        setLoading(false);
      },
    );
    return () => {
      active = false;
    };
  }, [reportId, onUnauthorized, reloadTick]);

  function handleActionError(e: unknown, fallback: string, prefix = "") {
    if (e instanceof ApiClientError && e.status === 401) {
      onUnauthorized?.();
      return;
    }
    const message = e instanceof Error && e.message ? e.message : fallback;
    setActionError(`${prefix}${message}`);
    if (e instanceof ApiClientError && (e.status === 409 || e.status === 404)) {
      setReloadTick((t) => t + 1);
    }
  }

  // sd26-38〜46: 問題なしとして閉じる
  async function handleClose() {
    setBusyAction("close");
    setActionError(null);
    setNotice(null);
    try {
      await closeReport(reportId);
      onBack();
    } catch (e: unknown) {
      handleActionError(e, "通報を閉じる処理に失敗しました。");
    } finally {
      setBusyAction(null);
    }
  }

  // sd26 ref 投稿の削除 → 16〜20: sd41(投稿の削除)を再利用し、削除できたら通報を対応済みにする。
  // 開いた時点で本人が消していた投稿は消さず、「投稿は削除済み」として対応済みにする(product-specs/通報.md)
  async function handleDeletePost() {
    if (!detail || detail.target.kind !== "post") return;
    const alreadyDeleted = detail.target.is_deleted && !deletedByAdmin;
    setBusyAction("delete-post");
    setActionError(null);
    setNotice(null);
    try {
      if (!detail.target.is_deleted) {
        await deletePostByAdmin(detail.target.post_id);
        setDeletedByAdminReportId(reportId);
        setDetail((prev) =>
          prev && prev.target.kind === "post"
            ? { ...prev, target: { ...prev.target, is_deleted: true } }
            : prev,
        );
      }
      const outcome = await resolveReport(
        reportId,
        alreadyDeleted ? "already_deleted" : "post_deleted",
      );
      setDetail((prev) =>
        prev ? { ...prev, status: outcome.status, action_detail: outcome.action_detail } : prev,
      );
      setNotice(
        alreadyDeleted
          ? "投稿は削除済みのため、通報を対応済みにしました。"
          : "投稿を削除し、通報を対応済みにしました。",
      );
    } catch (e: unknown) {
      handleActionError(e, "投稿の削除または対応済み更新に失敗しました。");
    } finally {
      setBusyAction(null);
    }
  }

  // sd26 ref イベントの削除(sd40) → 21〜25: sd40(イベントの削除)を再利用し、削除できたら通報を対応済みにする。
  // 開いた時点で主催者が消していたイベントは消さず、「イベントは削除済み」として対応済みにする(product-specs/通報.md)
  async function handleDeleteEvent() {
    if (!detail || detail.target.kind !== "event") return;
    const alreadyDeleted = detail.target.is_deleted && !deletedByAdmin;
    if (!detail.target.is_deleted) {
      const confirmed = window.confirm(
        `イベント「${detail.target.event_title}」を削除しますか？\n参加者には中止のお知らせが届きます。元に戻せません。`,
      );
      if (!confirmed) return;
    }
    setBusyAction("delete-event");
    setActionError(null);
    setNotice(null);
    let deletingEvent = false;
    try {
      if (!detail.target.is_deleted) {
        deletingEvent = true;
        await deleteEventByAdmin(detail.target.event_id);
        deletingEvent = false;
        setDeletedByAdminReportId(reportId);
        setDetail((prev) =>
          prev && prev.target.kind === "event"
            ? { ...prev, target: { ...prev.target, is_deleted: true } }
            : prev,
        );
      }
      const outcome = await resolveReport(
        reportId,
        alreadyDeleted ? "already_deleted" : "event_deleted",
      );
      setDetail((prev) =>
        prev ? { ...prev, status: outcome.status, action_detail: outcome.action_detail } : prev,
      );
      setNotice(
        alreadyDeleted
          ? "イベントは削除済みのため、通報を対応済みにしました。"
          : "イベントを削除し、通報を対応済みにしました。",
      );
    } catch (e: unknown) {
      if (deletingEvent) {
        handleActionError(
          e,
          "時間をおいて再度お試しください。",
          "イベントを削除できませんでした: ",
        );
      } else {
        handleActionError(e, "通報の対応済み更新に失敗しました。");
      }
    } finally {
      setBusyAction(null);
    }
  }

  // sd26-26〜37: アカウントを停止する
  async function handleSuspendUser() {
    const trimmed = suspendReason.trim();
    if (trimmed.length === 0) {
      setActionError("停止理由を入力してください。");
      return;
    }
    if (Array.from(trimmed).length > MAX_SUSPEND_REASON_CHARS) {
      setActionError(`停止理由は ${MAX_SUSPEND_REASON_CHARS} 文字以内で入力してください。`);
      return;
    }
    setBusyAction("suspend");
    setActionError(null);
    setNotice(null);
    try {
      const outcome = await suspendUserFromReport(reportId, trimmed);
      setDetail((prev) =>
        prev
          ? {
              ...prev,
              status: outcome.status,
              action_detail: outcome.action_detail,
              target_user_state: "suspended",
            }
          : prev,
      );
      setSuspendOpen(false);
      setNotice("アカウントを利用停止にし、通報を対応済みにしました。");
    } catch (e: unknown) {
      handleActionError(e, "アカウントの利用停止に失敗しました。");
    } finally {
      setBusyAction(null);
    }
  }

  const target = detail?.target;
  const userSuspended = detail?.target_user_state === "suspended";

  return (
    <>
      <div className="row sp">
        <div className="row">
          <h1>通報詳細</h1>
          {detail && (
            <span className={detail.status === "pending" ? "pill r" : "pill"}>
              {detail.status === "pending" ? "未対応" : "対応済み"}
            </span>
          )}
        </div>
        <button type="button" className="btn s m" onClick={onBack}>
          一覧に戻る
        </button>
      </div>

      {notice && <DoneBanner>{notice}</DoneBanner>}
      {loadError && <ErrorBanner>{loadError}</ErrorBanner>}
      {actionError && !suspendOpen && <ErrorBanner>{actionError}</ErrorBanner>}
      {loading && <p className="loading">読み込み中...</p>}

      {!loading && !loadError && detail && target && (
        <>
          <div
            style={{
              display: "grid",
              gridTemplateColumns: "repeat(2, minmax(0, 1fr))",
              gap: 16,
              alignItems: "start",
            }}
          >
            <div className="card" style={{ gap: 12 }}>
              <div className="row sp">
                <div className="b">{targetHeading(detail.target_type)}</div>
                {"is_deleted" in target && target.is_deleted && (
                  <span className="pl n">削除済み</span>
                )}
              </div>

              {target.kind === "post" && (
                <>
                  <div className="row">
                    <div className="av" />
                    <div>
                      <div className="b">{target.author_display_name ?? "（表示名なし）"}</div>
                      <div className="mut">
                        投稿 #{target.post_id}・{formatDateTime(target.posted_at)}
                        {target.is_edited && "（編集済み）"}
                        {target.reply_to_id != null && `・投稿 #${target.reply_to_id} へのコメント`}
                      </div>
                    </div>
                  </div>
                  <div className="t pre">{target.body}</div>
                  {target.media.length > 0 && (
                    <div className="row" style={{ flexWrap: "wrap" }}>
                      {target.media.map((m) => (
                        <a
                          key={m.sort_order}
                          className="mut"
                          href={resolveAdminMediaUrl(m.url)}
                          target="_blank"
                          rel="noreferrer"
                        >
                          {m.file_kind === "video" ? "動画" : `写真 ${m.sort_order}`}
                        </a>
                      ))}
                    </div>
                  )}
                </>
              )}

              {target.kind === "event" && (
                <>
                  <div className="row">
                    <div className="av" />
                    <div>
                      <div className="b">{target.event_title}</div>
                      <div className="mut">
                        イベント #{target.event_id}・主催：{target.organizer_display_name}
                      </div>
                    </div>
                  </div>
                  <div className="kv">
                    <KeyValue label="日時">
                      {formatEventPeriod(target.starts_at, target.ends_at)}
                    </KeyValue>
                    <KeyValue label="場所">{target.place_display}</KeyValue>
                    <KeyValue label="状態">
                      {target.is_deleted
                        ? "削除済み"
                        : target.event_status === 2
                          ? `中止（${target.cancel_reason ?? ""}）`
                          : "開催予定"}
                    </KeyValue>
                  </div>
                  <div className="t pre">{target.description ?? "（説明なし）"}</div>
                </>
              )}

              {target.kind === "user" && (
                <>
                  <div className="row">
                    <div className="av" />
                    <div>
                      <div className="b">{target.display_name ?? "（表示名なし）"}</div>
                      <div className="mut">
                        {target.email}
                        {target.student_number ? `・${target.student_number}` : ""}
                      </div>
                    </div>
                  </div>
                  <div className="kv">
                    <KeyValue label="区分">
                      {target.user_type === "staff" ? "教職員" : "学生"}
                      {target.department_name
                        ? `（${[target.college, target.department_name, target.grade != null ? `${target.grade}年` : null].filter(Boolean).join("・")}）`
                        : ""}
                    </KeyValue>
                    <KeyValue label="状態">{userStateLabel(target.state)}</KeyValue>
                    {target.suspend_reason && (
                      <KeyValue label="停止理由">{target.suspend_reason}</KeyValue>
                    )}
                  </div>
                </>
              )}

              {target.kind === "question" && (
                <>
                  <div className="row">
                    <div className="av" />
                    <div>
                      <div className="b">{target.author_display_name ?? "（表示名なし）"}</div>
                      <div className="mut">
                        イベント「{target.event_title}」の質問・{formatDateTime(target.posted_at)}
                      </div>
                    </div>
                  </div>
                  <div className="t pre">{target.body}</div>
                </>
              )}

              {target.kind === "direct_message" && (
                <>
                  <div className="row">
                    <div className="av" />
                    <div>
                      <div className="b">{target.sender_display_name ?? "（表示名なし）"}</div>
                      <div className="mut">
                        DM ルーム #{target.room_id}・{formatDateTime(target.sent_at)}
                      </div>
                    </div>
                  </div>
                  <div className="t pre">{target.body ?? "（添付のみ）"}</div>
                </>
              )}
            </div>

            <div className="card" style={{ gap: 12 }}>
              <div className="b">通報の内容</div>
              <div className="kv">
                <KeyValue label="理由">{detail.reason_label}</KeyValue>
                <KeyValue label="通報者">
                  {detail.reporter.display_name ?? "（表示名なし）"}（{detail.reporter.email}）
                </KeyValue>
                <KeyValue label="通報日時">{formatDateTime(detail.reported_at)}</KeyValue>
                <KeyValue label="詳細">{detail.detail ?? "なし"}</KeyValue>
                <KeyValue label="対象">
                  {targetTypeLabel(detail.target_type)} #{detail.target_id}・
                  {userStateLabel(detail.target_user_state)}
                </KeyValue>
                {detail.action_detail && <KeyValue label="対応">{detail.action_detail}</KeyValue>}
              </div>
            </div>
          </div>

          {detail.status === "pending" && (
            <div className="row">
              {target.kind === "post" && (
                <button
                  type="button"
                  className="btn"
                  disabled={busyAction !== null}
                  onClick={() => void handleDeletePost()}
                >
                  {busyAction === "delete-post"
                    ? "処理中..."
                    : target.is_deleted
                      ? "対応済みにする（投稿は削除済み）"
                      : "投稿を削除"}
                </button>
              )}
              {target.kind === "event" && (
                <button
                  type="button"
                  className="btn"
                  disabled={busyAction !== null}
                  onClick={() => void handleDeleteEvent()}
                >
                  {busyAction === "delete-event"
                    ? "処理中..."
                    : target.is_deleted && !deletedByAdmin
                      ? "対応済みにする（イベントは削除済み）"
                      : target.is_deleted
                        ? "対応済みにする（イベントを削除）"
                        : "イベントを削除"}
                </button>
              )}
              <button
                type="button"
                className="btn s"
                disabled={busyAction !== null || userSuspended}
                onClick={() => {
                  setActionError(null);
                  setSuspendOpen(true);
                }}
              >
                {userSuspended ? "対象アカウントは停止済み" : "アカウントを停止"}
              </button>
              <button
                type="button"
                className="btn s"
                disabled={busyAction !== null}
                onClick={() => void handleClose()}
              >
                {busyAction === "close" ? "処理中..." : "問題なしとして閉じる"}
              </button>
            </div>
          )}
        </>
      )}

      {suspendOpen && detail && (
        // sd26-26〜37: 停止理由を書いて停止する(デザインの停止申請ダイアログと同じ形)
        <Dialog
          title="このアカウントを停止しますか？"
          onClose={busyAction === "suspend" ? undefined : () => setSuspendOpen(false)}
        >
          <div className="t" style={{ color: "var(--sub)" }}>
            ユーザー #{detail.target_user_id} を利用停止にし、この通報を対応済みにします。
          </div>
          <div className="fld" style={{ marginTop: 8 }}>
            <label htmlFor="rd-suspend-reason">
              停止理由<span className="rq">（必須・500 文字以内）</span>
            </label>
            <textarea
              id="rd-suspend-reason"
              className="in ta"
              value={suspendReason}
              onChange={(e) => setSuspendReason(e.target.value)}
              disabled={busyAction !== null}
            />
          </div>
          {actionError && (
            <div className="t" role="alert" style={{ color: "var(--danger-ink)" }}>
              {actionError}
            </div>
          )}
          <div className="row acts">
            <button
              type="button"
              className="btn s"
              disabled={busyAction !== null}
              onClick={() => setSuspendOpen(false)}
            >
              キャンセル
            </button>
            <button
              type="button"
              className="btn x"
              disabled={busyAction !== null || userSuspended}
              onClick={() => void handleSuspendUser()}
            >
              {busyAction === "suspend" ? "停止中..." : "停止する"}
            </button>
          </div>
        </Dialog>
      )}
    </>
  );
}

function targetHeading(type: ReportTargetType): string {
  switch (type) {
    case "post":
      return "通報された投稿";
    case "event":
      return "通報されたイベント";
    case "user":
      return "通報されたアカウント";
    case "question":
      return "通報された質問";
    case "direct_message":
      return "通報されたメッセージ";
  }
}
