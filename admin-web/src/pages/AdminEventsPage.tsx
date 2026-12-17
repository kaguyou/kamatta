// sd36 イベント画面（管理者）
import { useEffect, useState, type FormEvent } from "react";
import {
  deleteEventByAdmin,
  eventDisplayStatusLabel,
  fetchAdminEventDetail,
  fetchAdminEvents,
  type AdminEventDetail,
  type AdminEventListItem,
  type AdminEventStatusFilter,
} from "../api/adminEvents";
import { ApiClientError } from "../api/client";
import { formatDateTime } from "../routes";

type AdminEventsPageProps = {
  onUnauthorized?: () => void;
};

export function AdminEventsPage({ onUnauthorized }: AdminEventsPageProps) {
  const [keywordInput, setKeywordInput] = useState("");
  const [appliedKeyword, setAppliedKeyword] = useState("");
  const [statusFilter, setStatusFilter] = useState<AdminEventStatusFilter>("all");
  const [events, setEvents] = useState<AdminEventListItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [detailError, setDetailError] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [deletingId, setDeletingId] = useState<number | null>(null);
  const [reloadTick, setReloadTick] = useState(0);
  const [selectedDetail, setSelectedDetail] = useState<AdminEventDetail | null>(null);
  const [loadingDetail, setLoadingDetail] = useState(false);

  useEffect(() => {
    let active = true;
    fetchAdminEvents(appliedKeyword, statusFilter).then(
      (list) => {
        if (!active) return;
        setEvents(list);
        setLoadError(null);
        setLoading(false);
      },
      (e: unknown) => {
        if (!active) return;
        if (e instanceof ApiClientError && e.status === 401) {
          onUnauthorized?.();
          return;
        }
        setLoadError(e instanceof Error ? e.message : "イベント一覧の取得に失敗しました。");
        setLoading(false);
      },
    );
    return () => {
      active = false;
    };
  }, [appliedKeyword, statusFilter, onUnauthorized, reloadTick]);

  function handleSearchSubmit(e: FormEvent) {
    e.preventDefault();
    if (keywordInput === appliedKeyword) return;
    setAppliedKeyword(keywordInput);
    setLoading(true);
  }

  async function handleOpenDetail(eventId: number) {
    setLoadingDetail(true);
    setDetailError(null);
    try {
      const detail = await fetchAdminEventDetail(eventId);
      setSelectedDetail(detail);
    } catch (e: unknown) {
      if (e instanceof ApiClientError && e.status === 401) {
        onUnauthorized?.();
        return;
      }
      setDetailError(e instanceof Error ? e.message : "イベント詳細の取得に失敗しました。");
    } finally {
      setLoadingDetail(false);
    }
  }

  // sd36 ref イベントの削除(sd40): DELETE /events/{event_id} を再利用して削除する
  async function handleDelete(event: { event_id: number; event_title: string }) {
    const confirmed = window.confirm(
      `イベント「${event.event_title}」を削除しますか？\n参加者には中止のお知らせが届きます。元に戻せません。`,
    );
    if (!confirmed) return;
    setDeletingId(event.event_id);
    setActionError(null);
    setNotice(null);
    try {
      await deleteEventByAdmin(event.event_id);
      setEvents((prev) => prev.filter((e) => e.event_id !== event.event_id));
      setSelectedDetail((prev) => (prev?.event_id === event.event_id ? null : prev));
      setNotice(`イベント「${event.event_title}」を削除しました。`);
    } catch (e: unknown) {
      if (e instanceof ApiClientError && e.status === 401) {
        onUnauthorized?.();
        return;
      }
      const message =
        e instanceof Error && e.message ? e.message : "時間をおいて再度お試しください。";
      setActionError(`イベントを削除できませんでした: ${message}`);
      if (e instanceof ApiClientError && e.status === 404) {
        setSelectedDetail((prev) => (prev?.event_id === event.event_id ? null : prev));
        setReloadTick((t) => t + 1);
      }
    } finally {
      setDeletingId(null);
    }
  }

  return (
    <section>
      <h2>イベント管理</h2>

      <form className="search-form" onSubmit={handleSearchSubmit}>
        <input
          type="search"
          aria-label="イベント検索"
          placeholder="イベント名・主催者名で絞り込み"
          value={keywordInput}
          onChange={(e) => setKeywordInput(e.target.value)}
        />
        <button type="submit" className="btn-primary">
          絞り込む
        </button>
      </form>

      <div className="tab-bar" role="tablist" aria-label="イベント状態フィルタ">
        {(
          [
            { key: "all", label: "すべて" },
            { key: "upcoming", label: "開催前" },
            { key: "canceled", label: "中止" },
            { key: "ended", label: "終了" },
            { key: "reported", label: "通報あり" },
          ] as const
        ).map((tab) => (
          <button
            key={tab.key}
            type="button"
            role="tab"
            aria-selected={statusFilter === tab.key}
            className={statusFilter === tab.key ? "tab-button active" : "tab-button"}
            onClick={() => {
              if (tab.key === statusFilter) return;
              setStatusFilter(tab.key);
              setLoading(true);
            }}
          >
            {tab.label}
          </button>
        ))}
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
      {detailError && (
        <p role="alert" className="alert-error">
          {detailError}
        </p>
      )}
      {actionError && (
        <p role="alert" className="alert-error">
          {actionError}
        </p>
      )}
      {loading && <p>読み込み中...</p>}
      {loadingDetail && <p>詳細を読み込み中...</p>}

      {!loading && !loadError && (
        <table className="data-table">
          <thead>
            <tr>
              <th>イベント名</th>
              <th>主催</th>
              <th>日時</th>
              <th>場所</th>
              <th>参加人数</th>
              <th>状態 / 通報</th>
              <th>操作</th>
            </tr>
          </thead>
          <tbody>
            {events.length === 0 ? (
              <tr>
                <td colSpan={7} className="empty-cell">
                  該当するイベントはありません。
                </td>
              </tr>
            ) : (
              events.map((ev) => (
                <tr key={ev.event_id}>
                  <td>
                    <strong
                      className={ev.display_status === "canceled" ? "text-canceled" : undefined}
                    >
                      {ev.event_title}
                    </strong>
                  </td>
                  <td>{ev.organizer_display_name}</td>
                  <td>
                    {formatDateTime(ev.starts_at)} 〜 {formatDateTime(ev.ends_at)}
                  </td>
                  <td>{ev.place_display}</td>
                  <td>
                    {ev.has_capacity && ev.capacity != null
                      ? `${ev.participant_count} / ${ev.capacity} 名`
                      : `${ev.participant_count} 名`}
                  </td>
                  <td>
                    <span
                      className={
                        ev.display_status === "canceled"
                          ? "badge badge-danger"
                          : ev.display_status === "ended"
                            ? "badge badge-pending"
                            : "badge badge-executed"
                      }
                    >
                      {eventDisplayStatusLabel(ev.display_status)}
                    </span>{" "}
                    {ev.report_count > 0 && (
                      <span className="badge badge-danger">通報 {ev.report_count} 件</span>
                    )}
                  </td>
                  <td className="actions-cell">
                    <button
                      type="button"
                      className="btn-secondary"
                      onClick={() => void handleOpenDetail(ev.event_id)}
                    >
                      詳細
                    </button>
                    <button
                      type="button"
                      className="btn-danger"
                      disabled={deletingId === ev.event_id}
                      onClick={() => void handleDelete(ev)}
                    >
                      {deletingId === ev.event_id ? "削除中..." : "削除"}
                    </button>
                  </td>
                </tr>
              ))
            )}
          </tbody>
        </table>
      )}

      {selectedDetail && (
        <div className="modal-backdrop" role="dialog" aria-modal="true" aria-label="イベント詳細">
          <div className="card modal-card">
            <h3>{selectedDetail.event_title}</h3>
            <dl className="detail-list">
              <dt>主催</dt>
              <dd>
                {selectedDetail.organizer_display_name}（ID: {selectedDetail.organizer_id}）
              </dd>
              <dt>開催日時</dt>
              <dd>
                {formatDateTime(selectedDetail.starts_at)} 〜{" "}
                {formatDateTime(selectedDetail.ends_at)}
              </dd>
              <dt>場所</dt>
              <dd>{selectedDetail.place_display}</dd>
              <dt>状態</dt>
              <dd>
                {eventDisplayStatusLabel(selectedDetail.display_status)}
                {selectedDetail.cancel_reason ? `（理由: ${selectedDetail.cancel_reason}）` : ""}
              </dd>
              <dt>参加人数</dt>
              <dd>
                {selectedDetail.has_capacity && selectedDetail.capacity != null
                  ? `${selectedDetail.participant_count} / ${selectedDetail.capacity} 名`
                  : `${selectedDetail.participant_count} 名（定員なし）`}
              </dd>
              <dt>公開範囲</dt>
              <dd>
                {selectedDetail.visibility === 2
                  ? `学科限定（${selectedDetail.visibility_department_names.join("・") || "指定あり"}）`
                  : "学内全体"}
              </dd>
              <dt>通報件数</dt>
              <dd>
                計 {selectedDetail.report_count} 件（未対応 {selectedDetail.pending_report_count}{" "}
                件）
              </dd>
              <dt>説明</dt>
              <dd className="preserve-lines">{selectedDetail.description ?? "—"}</dd>
            </dl>
            <div className="button-row">
              <button
                type="button"
                className="btn-danger"
                disabled={deletingId === selectedDetail.event_id}
                onClick={() => void handleDelete(selectedDetail)}
              >
                {deletingId === selectedDetail.event_id ? "削除中..." : "このイベントを削除"}
              </button>
              <button
                type="button"
                className="btn-secondary"
                onClick={() => setSelectedDetail(null)}
              >
                閉じる
              </button>
            </div>
          </div>
        </div>
      )}
    </section>
  );
}
