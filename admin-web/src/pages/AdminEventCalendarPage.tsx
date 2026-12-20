// sd38 イベントカレンダー画面（管理者）(P2-Admin-Calendar)
import { useEffect, useMemo, useState } from "react";
import {
  deleteEventByAdmin,
  fetchAdminEventCalendar,
  fetchAdminEventDetail,
  type AdminEventCalendarItem,
  type AdminEventDetail,
} from "../api/adminEvents";
import { ApiClientError } from "../api/client";
import { DoneBanner, ErrorBanner } from "../components/Banner";
import { EventDetailDialog, EventStatusPill } from "../components/EventParts";
import { ChevronLeftIcon, ChevronRightIcon } from "../components/icons";
import { buildMonthCells, cellKey, type DayCell } from "../utils/calendarCells";
import { formatMonthDayWeek, formatTimeRange, jstDateKey, jstToday } from "../utils/dateFormat";
import { participantsLabel } from "../utils/eventLabels";

const WEEKDAYS = ["日", "月", "火", "水", "木", "金", "土"];

type AdminEventCalendarPageProps = {
  /** 開く月。指定したときは日付を選ばずに開く(指定しなければ今月を開き、今日を選ぶ) */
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
      return { year: initialYear, month: initialMonth, selected: null };
    }
    const today = jstToday();
    return { year: today.year, month: today.month, selected: cellKey(today) };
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
  const [selectedDateKey, setSelectedDateKey] = useState<string | null>(initial.selected);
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
  const todayKey = cellKey(jstToday());

  // 取り直しの読み込み中表示は、月を変えたときに出す(effect の中で setState しない)
  function showMonth(nextYear: number, nextMonth: number, select: string | null) {
    setSelectedDateKey(select);
    if (nextYear === year && nextMonth === month) return;
    setYear(nextYear);
    setMonth(nextMonth);
    setLoading(true);
  }

  function moveMonth(delta: number) {
    const next = new Date(Date.UTC(year, month - 1 + delta, 1));
    showMonth(next.getUTCFullYear(), next.getUTCMonth() + 1, null);
  }

  function moveToday() {
    const today = jstToday();
    showMonth(today.year, today.month, cellKey(today));
  }

  function selectCell(c: DayCell) {
    if (c.out) {
      showMonth(c.year, c.month, cellKey(c));
    } else {
      setSelectedDateKey(cellKey(c));
    }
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
  const selectedParts = selectedDateKey?.split("-").map(Number) ?? null;

  return (
    <>
      <div className="row sp">
        <h1>イベントカレンダー</h1>
        <span className="mut">学内で投稿されたイベントの一覧（全体カレンダー）</span>
      </div>

      {notice && <DoneBanner>{notice}</DoneBanner>}
      {loadError && <ErrorBanner>{loadError}</ErrorBanner>}
      {detailError && <ErrorBanner>{detailError}</ErrorBanner>}
      {actionError && <ErrorBanner>{actionError}</ErrorBanner>}

      <div className="two">
        <section className="card cal">
          <div className="mh">
            <h2>
              {year}年 {month}月
            </h2>
            <button type="button" className="btn s m" onClick={moveToday}>
              今日
            </button>
            <button type="button" className="nb" aria-label="前の月" onClick={() => moveMonth(-1)}>
              <ChevronLeftIcon />
            </button>
            <button type="button" className="nb" aria-label="次の月" onClick={() => moveMonth(1)}>
              <ChevronRightIcon />
            </button>
          </div>
          <div className="wk">
            {WEEKDAYS.map((w, i) => (
              <span key={w} className={i === 0 ? "su" : i === 6 ? "sa" : undefined}>
                {w}
              </span>
            ))}
          </div>
          {loading ? (
            <p className="loading" style={{ padding: "24px 0" }}>
              読み込み中...
            </p>
          ) : (
            <div className="gr" role="group" aria-label="月のカレンダー">
              {cells.map((c, idx) => {
                const key = cellKey(c);
                // 前後の月のマスは、その月を取得していないのでイベントを出さない
                const list = c.out ? [] : (eventsByDay.get(key) ?? []);
                const dow = idx % 7;
                const cls = [
                  "dc",
                  c.out ? "out" : "",
                  dow === 0 ? "su" : dow === 6 ? "sa" : "",
                  key === todayKey ? "td" : "",
                  key === selectedDateKey ? "sel" : "",
                ]
                  .filter(Boolean)
                  .join(" ");
                // 中止と通報ありは両方つくことがある。読み上げにもどちらも入れる
                const label = [
                  `${c.month}月${c.day}日`,
                  ...list.map(
                    (ev) =>
                      ev.event_title +
                      (ev.display_status === "canceled" ? "（中止）" : "") +
                      (ev.report_count > 0 ? "（通報あり）" : ""),
                  ),
                ].join("、");
                return (
                  <button
                    key={key}
                    type="button"
                    className={cls}
                    aria-label={label}
                    aria-pressed={key === selectedDateKey}
                    onClick={() => selectCell(c)}
                  >
                    <span className="n">{c.day}</span>
                    {list.map((ev) => {
                      // 通報ありの赤(.r)は中止(.x)にも重ねる(中止でも通報が残っているのを見落とさない)
                      const chip = [
                        "ec",
                        ev.display_status === "canceled" ? "x" : "",
                        ev.report_count > 0 ? "r" : "",
                      ]
                        .filter(Boolean)
                        .join(" ");
                      return ev.display_status === "canceled" ? (
                        <span key={ev.event_id} className={chip}>
                          <em>中止</em>
                          <s>{ev.event_title}</s>
                        </span>
                      ) : (
                        <span key={ev.event_id} className={chip}>
                          {ev.event_title}
                        </span>
                      );
                    })}
                  </button>
                );
              })}
            </div>
          )}
          <div className="row" style={{ gap: 16, marginTop: 4 }}>
            <span className="mut lg-item">
              <i style={{ background: "var(--primary-soft)" }} />
              イベント
            </span>
            <span className="mut lg-item">
              <i style={{ background: "var(--danger-bg)" }} />
              通報あり
            </span>
            <span className="mut lg-item">
              <em className="cxt">中止</em>
              <s>取り消し線</s>で表示
            </span>
          </div>
        </section>

        <aside className="card side" aria-label="選択日のイベント一覧">
          {selectedParts && (
            <div className="b" style={{ fontSize: 16 }}>
              {formatMonthDayWeek(selectedParts[0], selectedParts[1], selectedParts[2])}のイベント
            </div>
          )}
          {selectedDateKey && !loading && dayEvents.length === 0 && (
            <span className="mut">この日のイベントはありません。</span>
          )}
          {dayEvents.map((ev) => (
            <div key={ev.event_id} className="it">
              <div className="row sp" style={{ alignItems: "flex-start" }}>
                <b className={ev.display_status === "canceled" ? "cx" : undefined}>
                  {ev.event_title}
                </b>
                <span className="row" style={{ gap: 6, flex: "none" }}>
                  {ev.report_count > 0 && <span className="pl r">通報 {ev.report_count}件</span>}
                  <EventStatusPill status={ev.display_status} />
                </span>
              </div>
              <span className="mut">
                {formatTimeRange(ev.starts_at, ev.ends_at)} · {ev.place_display}
              </span>
              <span className="mut">
                主催：{ev.organizer_display_name} · {participantsLabel(ev)}
              </span>
              <div className="row" style={{ gap: 8, marginTop: 4 }}>
                <button
                  type="button"
                  className="btn s m"
                  style={{ flex: 1 }}
                  onClick={() => void handleOpenDetail(ev.event_id)}
                >
                  詳細
                </button>
                <button
                  type="button"
                  className="btn d m"
                  style={{ flex: 1 }}
                  disabled={deletingId === ev.event_id}
                  onClick={() => void handleDelete(ev)}
                >
                  {deletingId === ev.event_id ? "削除中..." : "削除"}
                </button>
              </div>
            </div>
          ))}
          <p className="mut" style={{ margin: 0, lineHeight: 1.6 }}>
            日付を選ぶと、その日のイベントがここに表示されます。
          </p>
        </aside>
      </div>

      {selectedDetail && (
        <EventDetailDialog
          detail={selectedDetail}
          deleting={deletingId === selectedDetail.event_id}
          onDelete={() => void handleDelete(selectedDetail)}
          onClose={() => setSelectedDetail(null)}
        />
      )}
    </>
  );
}
