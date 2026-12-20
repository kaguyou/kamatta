// sd36 イベント画面（管理者）
import { useEffect, useState, type FormEvent } from "react";
import {
  deleteEventByAdmin,
  fetchAdminEventDetail,
  fetchAdminEvents,
  type AdminEventDetail,
  type AdminEventListItem,
  type AdminEventStatusFilter,
} from "../api/adminEvents";
import { ApiClientError } from "../api/client";
import { DoneBanner, ErrorBanner } from "../components/Banner";
import { EventDetailDialog, EventStatusPill } from "../components/EventParts";
import { SearchIcon } from "../components/icons";
import { formatEventStart } from "../utils/dateFormat";
import { participantsLabel } from "../utils/eventLabels";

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
    <>
      <div className="row sp">
        <h1>イベント</h1>
        {!loading && !loadError && <span className="mut">全 {events.length}件</span>}
      </div>

      <div className="row" style={{ gap: 12 }}>
        <form className="sch" role="search" onSubmit={handleSearchSubmit}>
          {/* 虫眼鏡を押しても検索できる(Enter のほかに押す場所を残す) */}
          <button type="submit" className="sch-go" aria-label="検索">
            <SearchIcon />
          </button>
          <input
            aria-label="イベント検索"
            placeholder="イベント名・主催者で検索"
            value={keywordInput}
            onChange={(e) => setKeywordInput(e.target.value)}
          />
        </form>
        <div className="chips" role="group" aria-label="イベント状態フィルタ">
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
              aria-pressed={statusFilter === tab.key}
              className={statusFilter === tab.key ? "on" : undefined}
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
      </div>

      {notice && <DoneBanner>{notice}</DoneBanner>}
      {loadError && <ErrorBanner>{loadError}</ErrorBanner>}
      {detailError && <ErrorBanner>{detailError}</ErrorBanner>}
      {actionError && <ErrorBanner>{actionError}</ErrorBanner>}
      {loading && <p className="loading">読み込み中...</p>}
      {loadingDetail && <p className="loading">詳細を読み込み中...</p>}

      {!loading && !loadError && (
        <div className="card tbl">
          <table className="cmp">
            <thead>
              <tr>
                <th>イベント名</th>
                <th>主催</th>
                <th>日時</th>
                <th>場所</th>
                <th>参加</th>
                <th>状態</th>
                <th></th>
              </tr>
            </thead>
            <tbody>
              {events.length === 0 ? (
                <tr>
                  <td colSpan={7} className="empty">
                    該当するイベントはありません。
                  </td>
                </tr>
              ) : (
                events.map((ev) => (
                  <tr
                    key={ev.event_id}
                    className={ev.display_status === "canceled" ? "cxr" : undefined}
                  >
                    <td>
                      <b>{ev.event_title}</b>
                      {ev.report_count > 0 && (
                        <>
                          {" "}
                          <span className="pl r" style={{ marginLeft: 6 }}>
                            通報 {ev.report_count}件
                          </span>
                        </>
                      )}
                    </td>
                    <td>{ev.organizer_display_name}</td>
                    <td className="nw">{formatEventStart(ev.starts_at)}</td>
                    <td>{ev.place_display}</td>
                    <td className="nw">{participantsLabel(ev)}</td>
                    <td>
                      <EventStatusPill status={ev.display_status} />
                    </td>
                    <td>
                      <div className="row">
                        <button
                          type="button"
                          className="btn s m"
                          onClick={() => void handleOpenDetail(ev.event_id)}
                        >
                          詳細
                        </button>
                        <button
                          type="button"
                          className="btn d m"
                          disabled={deletingId === ev.event_id}
                          onClick={() => void handleDelete(ev)}
                        >
                          {deletingId === ev.event_id ? "削除中..." : "削除"}
                        </button>
                      </div>
                    </td>
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>
      )}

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
