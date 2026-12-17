// sd26 通報詳細画面
import { useEffect, useState } from "react";
import { deleteEventByAdmin } from "../api/adminEvents";
import { ApiClientError } from "../api/client";
import {
  closeReport,
  deletePostByAdmin,
  fetchReportDetail,
  resolveReport,
  suspendUserFromReport,
  targetTypeLabel,
  userStateLabel,
  type ReportDetail,
} from "../api/reports";
import { formatDateTime } from "../routes";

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
      setNotice("アカウントを利用停止にし、通報を対応済みにしました。");
    } catch (e: unknown) {
      handleActionError(e, "アカウントの利用停止に失敗しました。");
    } finally {
      setBusyAction(null);
    }
  }

  return (
    <section>
      <div className="section-header">
        <h2>通報詳細 #{reportId}</h2>
        <button type="button" className="btn-secondary" onClick={onBack}>
          一覧に戻る
        </button>
      </div>

      {notice && (
        <p role="status" className="alert-info">
          {notice}
        </p>
      )}
      {loadError && (
        <p role="alert" className="alert-error">
          {loadError}
        </p>
      )}
      {actionError && (
        <p role="alert" className="alert-error">
          {actionError}
        </p>
      )}
      {loading && <p>読み込み中...</p>}

      {!loading && !loadError && detail && (
        <div className="stack-sections">
          <div className="card">
            <h3>通報情報</h3>
            <dl className="detail-list">
              <dt>状態</dt>
              <dd>
                <span
                  className={
                    detail.status === "pending" ? "badge badge-pending" : "badge badge-executed"
                  }
                >
                  {detail.status === "pending" ? "未対応" : "対応済み"}
                </span>
                {detail.action_detail && `（${detail.action_detail}）`}
              </dd>
              <dt>通報対象</dt>
              <dd>
                {targetTypeLabel(detail.target_type)} #{detail.target_id}
              </dd>
              <dt>理由</dt>
              <dd>{detail.reason_label}</dd>
              <dt>詳細</dt>
              <dd>{detail.detail ?? "—"}</dd>
              <dt>通報者</dt>
              <dd>
                {detail.reporter.display_name ?? "（表示名なし）"}（{detail.reporter.email}）
              </dd>
              <dt>通報日時</dt>
              <dd>{formatDateTime(detail.reported_at)}</dd>
              <dt>対象ユーザーの状態</dt>
              <dd>
                ユーザー #{detail.target_user_id}：{userStateLabel(detail.target_user_state)}
              </dd>
            </dl>
          </div>

          <div className="card">
            <h3>通報された対象の内容</h3>
            {detail.target.kind === "post" && (
              <dl className="detail-list">
                <dt>投稿ID</dt>
                <dd>
                  #{detail.target.post_id}
                  {detail.target.reply_to_id != null &&
                    `（投稿 #${detail.target.reply_to_id} へのコメント）`}
                </dd>
                <dt>投稿者</dt>
                <dd>
                  {detail.target.author_display_name ?? "（表示名なし）"}（ID:{" "}
                  {detail.target.author_id}）
                </dd>
                <dt>公開範囲</dt>
                <dd>
                  {detail.target.visibility === "selected_departments"
                    ? "選んだ学科だけ"
                    : "学内全体"}
                </dd>
                <dt>投稿日時</dt>
                <dd>
                  {formatDateTime(detail.target.posted_at)}
                  {detail.target.is_edited && "（編集済み）"}
                </dd>
                <dt>本文</dt>
                <dd className="preserve-lines">{detail.target.body}</dd>
                <dt>削除状態</dt>
                <dd>{detail.target.is_deleted ? "削除済み" : "公開中"}</dd>
                {detail.target.media.length > 0 && (
                  <>
                    <dt>添付</dt>
                    <dd>
                      {detail.target.media.map((m) => (
                        <div key={m.sort_order}>
                          <a href={m.url} target="_blank" rel="noreferrer">
                            {m.file_kind === "video" ? "動画" : `写真 ${m.sort_order}`}
                          </a>
                        </div>
                      ))}
                    </dd>
                  </>
                )}
              </dl>
            )}

            {detail.target.kind === "event" && (
              <dl className="detail-list">
                <dt>イベント名</dt>
                <dd>{detail.target.event_title}</dd>
                <dt>主催者</dt>
                <dd>
                  {detail.target.organizer_display_name}（ID: {detail.target.organizer_id}）
                </dd>
                <dt>日時</dt>
                <dd>
                  {formatDateTime(detail.target.starts_at)} 〜{" "}
                  {formatDateTime(detail.target.ends_at)}
                </dd>
                <dt>場所</dt>
                <dd>{detail.target.place_display}</dd>
                <dt>説明</dt>
                <dd className="preserve-lines">{detail.target.description ?? "—"}</dd>
                <dt>状態</dt>
                <dd>
                  {detail.target.is_deleted
                    ? "削除済み"
                    : detail.target.event_status === 2
                      ? `中止（${detail.target.cancel_reason ?? ""}）`
                      : "開催予定"}
                </dd>
              </dl>
            )}

            {detail.target.kind === "user" && (
              <dl className="detail-list">
                <dt>表示名</dt>
                <dd>{detail.target.display_name ?? "（表示名なし）"}</dd>
                <dt>メール / 学籍番号</dt>
                <dd>
                  {detail.target.email}
                  {detail.target.student_number ? ` / ${detail.target.student_number}` : ""}
                </dd>
                <dt>区分 / 所属</dt>
                <dd>
                  {detail.target.user_type === "staff" ? "教職員" : "学生"}
                  {detail.target.department_name
                    ? `（${detail.target.college ?? ""} ${detail.target.department_name}${detail.target.grade != null ? ` ${detail.target.grade}年` : ""}）`
                    : ""}
                </dd>
                <dt>状態</dt>
                <dd>{userStateLabel(detail.target.state)}</dd>
                {detail.target.suspend_reason && (
                  <>
                    <dt>停止理由</dt>
                    <dd>{detail.target.suspend_reason}</dd>
                  </>
                )}
              </dl>
            )}

            {detail.target.kind === "question" && (
              <dl className="detail-list">
                <dt>対象イベント</dt>
                <dd>
                  {detail.target.event_title}（ID: {detail.target.event_id}）
                </dd>
                <dt>投稿者</dt>
                <dd>
                  {detail.target.author_display_name ?? "（表示名なし）"}（ID:{" "}
                  {detail.target.author_id}）
                </dd>
                <dt>投稿日時</dt>
                <dd>{formatDateTime(detail.target.posted_at)}</dd>
                <dt>内容</dt>
                <dd className="preserve-lines">{detail.target.body}</dd>
                <dt>削除状態</dt>
                <dd>{detail.target.is_deleted ? "削除済み" : "公開中"}</dd>
              </dl>
            )}

            {detail.target.kind === "direct_message" && (
              <dl className="detail-list">
                <dt>ルームID</dt>
                <dd>#{detail.target.room_id}</dd>
                <dt>送信者</dt>
                <dd>
                  {detail.target.sender_display_name ?? "（表示名なし）"}（ID:{" "}
                  {detail.target.sender_id}）
                </dd>
                <dt>送信日時</dt>
                <dd>{formatDateTime(detail.target.sent_at)}</dd>
                <dt>本文</dt>
                <dd className="preserve-lines">{detail.target.body ?? "（添付のみ）"}</dd>
                <dt>削除状態</dt>
                <dd>{detail.target.is_deleted ? "削除済み" : "表示中"}</dd>
              </dl>
            )}
          </div>

          {detail.status === "pending" && (
            <div className="card">
              <h3>対応操作</h3>

              {detail.target.kind === "post" && (
                <div className="action-block">
                  <button
                    type="button"
                    className="btn-danger"
                    disabled={busyAction !== null}
                    onClick={() => void handleDeletePost()}
                  >
                    {busyAction === "delete-post"
                      ? "処理中..."
                      : detail.target.is_deleted
                        ? "対応済みにする（投稿は削除済み）"
                        : "投稿を削除"}
                  </button>
                </div>
              )}

              {detail.target.kind === "event" && (
                <div className="action-block">
                  <button
                    type="button"
                    className={
                      detail.target.is_deleted && !deletedByAdmin ? "btn-secondary" : "btn-danger"
                    }
                    disabled={busyAction !== null}
                    onClick={() => void handleDeleteEvent()}
                  >
                    {busyAction === "delete-event"
                      ? "処理中..."
                      : detail.target.is_deleted && !deletedByAdmin
                        ? "対応済みにする（イベントは削除済み）"
                        : detail.target.is_deleted
                          ? "対応済みにする（イベントを削除）"
                          : "イベントを削除"}
                  </button>
                </div>
              )}

              <div className="action-block stack-form narrow-form">
                <label>
                  停止理由（500 文字以内・必須）
                  <textarea
                    rows={3}
                    value={suspendReason}
                    onChange={(e) => setSuspendReason(e.target.value)}
                    disabled={busyAction !== null || detail.target_user_state === "suspended"}
                  />
                </label>
                <div className="button-row">
                  <button
                    type="button"
                    className="btn-danger"
                    disabled={busyAction !== null || detail.target_user_state === "suspended"}
                    onClick={() => void handleSuspendUser()}
                  >
                    {busyAction === "suspend"
                      ? "停止中..."
                      : detail.target_user_state === "suspended"
                        ? "対象アカウントは停止済み"
                        : "アカウントを停止"}
                  </button>
                  <button
                    type="button"
                    className="btn-secondary"
                    disabled={busyAction !== null}
                    onClick={() => void handleClose()}
                  >
                    {busyAction === "close" ? "処理中..." : "問題なしとして閉じる"}
                  </button>
                </div>
              </div>
            </div>
          )}
        </div>
      )}
    </section>
  );
}
