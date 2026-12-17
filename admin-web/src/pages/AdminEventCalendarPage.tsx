// sd38 イベントカレンダー画面（管理者）
import { useEffect, useMemo, useState } from "react";
import {
  deleteEventByAdmin,
  eventDisplayStatusLabel,
  fetchAdminEventCalendar,
  fetchAdminEventDetail,
  type AdminEventCalendarItem,
  type AdminEventDetail,
} from "../api/adminEvents";
import { ApiClientError } from "../api/client";
import { formatDateTime } from "../routes";

const JST_OFFSET_MS = 9 * 60 * 60 * 1000;
const WEEKDAYS = ["日", "月", "火", "水", "木", "金", "土"];

function currentJstYearMonth(): { year: number; month: number } {
  const jst = new Date(Date.now() + JST_OFFSET_MS);
  return { year: jst.getUTCFullYear(), month: jst.getUTCMonth() + 1 };
}

function jstDateKey(iso: string): string {
  const ms = Date.parse(iso);
  if (Number.isNaN(ms)) return "";
  const jst = new Date(ms + JST_OFFSET_MS);
  const y = jst.getUTCFullYear();
  const m = String(jst.getUTCMonth() + 1).padStart(2, "0");
  const d = String(jst.getUTCDate()).padStart(2, "0");
  return `${y}-${m}-${d}`;
}

function pad2(n: number): string {
  return String(n).padStart(2, "0");
}

function buildMonthCells(year: number, month: number): (number | null)[] {
  const firstDow = new Date(Date.UTC(year, month - 1, 1)).getUTCDay();
  const daysInMonth = new Date(Date.UTC(year, month, 0)).getUTCDate();
  const cells: (number | null)[] = [];
  for (let i = 0; i < firstDow; i += 1) {
    cells.push(null);
  }
  for (let day = 1; day <= daysInMonth; day += 1) {
    cells.push(day);
  }
  while (cells.length % 7 !== 0) {
    cells.push(null);
  }
  return cells;
}

type AdminEventCalendarPageProps = {
  initialYear?: number;
  initialMonth?: number;
  onUnauthorized?: () => void;
};

export function AdminEventCalendarPage({
  initialYear,
  initialMonth,
  onUnauthorized,
}: AdminEventCalendarPageProps) {
  const initial = useMemo(() => {
    if (initialYear != null && initialMonth != null) {
      return { year: initialYear, month: initialMonth };
    }
    return currentJstYearMonth();
  }, [initialYear, initialMonth]);

  const [year, setYear] = useState(initial.year);
  const [month, setMonth] = useState(initial.month);
  const [events, setEvents] = useState<AdminEventCalendarItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [detailError, setDetailError] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [deletingId, setDeletingId] = useState<number | null>(null);
  const [reloadTick, setReloadTick] = useState(0);
  const [selectedDateKey, setSelectedDateKey] = useState<string | null>(null);
  const [selectedDetail, setSelectedDetail] = useState<AdminEventDetail | null>(null);

  useEffect(() => {
    let active = true;
    fetchAdminEventCalendar(year, month).then(
      (data) => {
        if (!active) return;
        setEvents(data.events);
        setLoadError(null);
        setLoading(false);
      },
      (e: unknown) => {
        if (!active) return;
        if (e instanceof ApiClientError && e.status === 401) {
          onUnauthorized?.();
          return;
        }
        setLoadError(e instanceof Error ? e.message : "カレンダーの取得に失敗しました。");
        setLoading(false);
      },
    );
    return () => {
      active = false;
    };
  }, [year, month, onUnauthorized, reloadTick]);

  const eventsByDay = useMemo(() => {
    const map = new Map<string, AdminEventCalendarItem[]>();
    for (const ev of events) {
      const key = jstDateKey(ev.starts_at);
      if (!key) continue;
      const list = map.get(key) ?? [];
      list.push(ev);
      map.set(key, list);
    }
    return map;
  }, [events]);

  const cells = useMemo(() => buildMonthCells(year, month), [year, month]);

  // 取り直しの読み込み中表示は、月を変えたときに出す(effect の中で setState しない)
  function showMonth(nextYear: number, nextMonth: number) {
    setSelectedDateKey(null);
    if (nextYear === year && nextMonth === month) return;
    setYear(nextYear);
    setMonth(nextMonth);
    setLoading(true);
  }

  function moveMonth(delta: number) {
    const next = new Date(Date.UTC(year, month - 1 + delta, 1));
    showMonth(next.getUTCFullYear(), next.getUTCMonth() + 1);
  }

  function moveToday() {
    const today = currentJstYearMonth();
    showMonth(today.year, today.month);
  }

  async function handleOpenDetail(eventId: number) {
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
    }
  }

  // sd38 ref イベントの削除(sd40): DELETE /events/{event_id} を再利用して削除する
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

  const dayEvents = selectedDateKey ? (eventsByDay.get(selectedDateKey) ?? []) : [];

  return (
    <section>
      <div className="section-header">
        <h2>
          イベントカレンダー（{year}年{month}月）
        </h2>
        <div className="button-row">
          <button type="button" className="btn-secondary" onClick={() => moveMonth(-1)}>
            前の月
          </button>
          <button type="button" className="btn-secondary" onClick={moveToday}>
            今日
          </button>
          <button type="button" className="btn-secondary" onClick={() => moveMonth(1)}>
            次の月
          </button>
        </div>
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

      {!loading && !loadError && (
        <div className="calendar-layout">
          <div className="card">
            <div className="calendar-grid">
              {WEEKDAYS.map((w) => (
                <div key={w} className="calendar-weekday">
                  {w}
                </div>
              ))}
              {cells.map((day, idx) => {
                if (day == null) {
                  return <div key={`empty-${idx}`} className="calendar-cell empty" />;
                }
                const key = `${year}-${pad2(month)}-${pad2(day)}`;
                const list = eventsByDay.get(key) ?? [];
                const active = selectedDateKey === key;
                return (
                  <button
                    key={key}
                    type="button"
                    className={active ? "calendar-cell active" : "calendar-cell"}
                    aria-label={`${year}年${month}月${day}日`}
                    onClick={() => setSelectedDateKey(key)}
                  >
                    <span className="calendar-day-num">{day}</span>
                    <ul className="calendar-event-list">
                      {list.map((ev) => {
                        const reported = ev.report_count > 0;
                        const canceled = ev.display_status === "canceled";
                        return (
                          <li
                            key={ev.event_id}
                            className={[
                              "calendar-event-chip",
                              reported ? "calendar-event-reported" : "",
                              canceled ? "calendar-event-canceled" : "",
                            ]
                              .filter(Boolean)
                              .join(" ")}
                          >
                            {canceled ? `【中止】${ev.event_title}` : ev.event_title}
                          </li>
                        );
                      })}
                    </ul>
                  </button>
                );
              })}
            </div>
          </div>

          <aside className="card calendar-side" aria-label="選択日のイベント一覧">
            <h3>{selectedDateKey ? `${selectedDateKey} のイベント` : "日付を選択してください"}</h3>
            {selectedDateKey && dayEvents.length === 0 && (
              <p className="muted">この日のイベントはありません。</p>
            )}
            {dayEvents.length > 0 && (
              <ul className="simple-list">
                {dayEvents.map((ev) => (
                  <li key={ev.event_id} className="calendar-side-item">
                    <div>
                      <strong
                        className={ev.display_status === "canceled" ? "text-canceled" : undefined}
                      >
                        {ev.event_title}
                      </strong>{" "}
                      {ev.display_status === "canceled" && (
                        <span className="badge badge-danger">中止</span>
                      )}{" "}
                      {ev.report_count > 0 && (
                        <span className="badge badge-danger">通報 {ev.report_count} 件</span>
                      )}
                    </div>
                    <div className="muted">
                      {ev.organizer_display_name} / {ev.place_display}
                    </div>
                    <div className="muted">
                      {formatDateTime(ev.starts_at)} 〜 {formatDateTime(ev.ends_at)}
                    </div>
                    <div className="button-row">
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
                    </div>
                  </li>
                ))}
              </ul>
            )}
          </aside>
        </div>
      )}

      {selectedDetail && (
        <div className="modal-backdrop" role="dialog" aria-modal="true" aria-label="イベント詳細">
          <div className="card modal-card">
            <h3>{selectedDetail.event_title}</h3>
            <dl className="detail-list">
              <dt>主催</dt>
              <dd>{selectedDetail.organizer_display_name}</dd>
              <dt>日時</dt>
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
