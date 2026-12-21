// sd37 学内マップ（施設状況）画面 (P2-Admin-Map)
import { useCallback, useEffect, useState, type CSSProperties, type ReactNode } from "react";
import { ApiClientError } from "../api/client";
import {
  deleteAdminCongestionPost,
  deleteAdminUsePlan,
  fetchAdminBuildingStatus,
  fetchAdminFacilityBuildings,
  fetchAdminOutdoorStatus,
  type AdminBuildingFacilityStatus,
  type AdminOutdoorFacilityStatus,
  type Building,
  type FacilityUsePlanItem,
} from "../api/facilities";
import { DoneBanner, ErrorBanner } from "../components/Banner";
import { formatAgo, formatDateTime, formatTimeRange } from "../utils/dateFormat";
import { fallbackMapPosition, parseMapPosition } from "../utils/mapPosition";

type PostFilter = "all" | "congestion" | "use_plan";
type PlaceSelection = { kind: "none" } | { kind: "building"; id: number } | { kind: "outdoor" };

type FacilitiesPageProps = {
  onUnauthorized?: () => void;
};

export function FacilitiesPage({ onUnauthorized }: FacilitiesPageProps) {
  const [buildings, setBuildings] = useState<Building[]>([]);
  const [loadingBuildings, setLoadingBuildings] = useState(true);
  const [selection, setSelection] = useState<PlaceSelection>({ kind: "none" });
  const [buildingStatus, setBuildingStatus] = useState<AdminBuildingFacilityStatus | null>(null);
  const [outdoorStatus, setOutdoorStatus] = useState<AdminOutdoorFacilityStatus | null>(null);
  const [loadingStatus, setLoadingStatus] = useState(false);
  const [filter, setFilter] = useState<PostFilter>("all");
  const [deletingKey, setDeletingKey] = useState<string | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const handleError = useCallback(
    (e: unknown, fallback: string) => {
      if (e instanceof ApiClientError && e.status === 401) {
        onUnauthorized?.();
        return;
      }
      setError(e instanceof Error ? e.message : fallback);
    },
    [onUnauthorized],
  );

  // sd37-1〜6: 建物一覧を取得する
  useEffect(() => {
    let active = true;
    fetchAdminFacilityBuildings().then(
      (rows) => {
        if (!active) return;
        setBuildings(rows);
        setLoadingBuildings(false);
      },
      (e: unknown) => {
        if (!active) return;
        handleError(e, "建物一覧の取得に失敗しました。");
        setLoadingBuildings(false);
      },
    );
    return () => {
      active = false;
    };
  }, [handleError]);

  // sd37-7〜18: 建物を選択して施設状況を取得する
  async function handleSelectBuilding(buildingId: number) {
    setSelection({ kind: "building", id: buildingId });
    setOutdoorStatus(null);
    setBuildingStatus(null);
    setFilter("all");
    setError(null);
    setMessage(null);
    setLoadingStatus(true);
    try {
      const status = await fetchAdminBuildingStatus(buildingId);
      setBuildingStatus(status);
    } catch (e: unknown) {
      handleError(e, "建物の施設状況の取得に失敗しました。");
    } finally {
      setLoadingStatus(false);
    }
  }

  // product-specs/施設.md (#85): 屋外の施設状況を取得する
  async function handleSelectOutdoor() {
    setSelection({ kind: "outdoor" });
    setBuildingStatus(null);
    setOutdoorStatus(null);
    setFilter("all");
    setError(null);
    setMessage(null);
    setLoadingStatus(true);
    try {
      const status = await fetchAdminOutdoorStatus();
      setOutdoorStatus(status);
    } catch (e: unknown) {
      handleError(e, "屋外の施設状況の取得に失敗しました。");
    } finally {
      setLoadingStatus(false);
    }
  }

  // sd37-21〜38: 混雑状況の投稿を論理削除し、集計と投稿数を更新する
  async function handleDeleteCongestion(facilityId: number, userId: number) {
    const key = `congestion:${facilityId}:${userId}`;
    setDeletingKey(key);
    setError(null);
    setMessage(null);
    try {
      const outcome = await deleteAdminCongestionPost(facilityId, userId);
      setBuildingStatus((prev) =>
        prev
          ? {
              ...prev,
              shared_facilities: outcome.shared_facilities,
              congestion_posts: prev.congestion_posts.filter(
                (p) => !(p.facility_id === facilityId && p.user_id === userId),
              ),
              recent_use_plan_count_1h: outcome.recent_use_plan_count_1h,
            }
          : prev,
      );
      setMessage("混雑状況の投稿を削除しました。");
    } catch (e: unknown) {
      handleError(e, "混雑状況の削除に失敗しました。");
    } finally {
      setDeletingKey(null);
    }
  }

  // sd37-21〜38: 施設利用予定の投稿を論理削除し、集計と投稿数を更新する
  async function handleDeleteUsePlan(usePlanId: number) {
    const key = `use_plan:${usePlanId}`;
    setDeletingKey(key);
    setError(null);
    setMessage(null);
    try {
      const outcome = await deleteAdminUsePlan(usePlanId);
      setBuildingStatus((prev) =>
        prev
          ? {
              ...prev,
              shared_facilities: outcome.shared_facilities,
              use_plans: prev.use_plans.filter((p) => p.use_plan_id !== usePlanId),
              recent_use_plan_count_1h: outcome.recent_use_plan_count_1h,
            }
          : prev,
      );
      setOutdoorStatus((prev) =>
        prev
          ? {
              ...prev,
              use_plans: prev.use_plans.filter((p) => p.use_plan_id !== usePlanId),
              recent_use_plan_count_1h: outcome.recent_use_plan_count_1h,
            }
          : prev,
      );
      setMessage("施設利用予定を削除しました。");
    } catch (e: unknown) {
      handleError(e, "施設利用予定の削除に失敗しました。");
    } finally {
      setDeletingKey(null);
    }
  }

  const shownBuildingStatus = selection.kind === "building" ? buildingStatus : null;
  const shownOutdoorStatus = selection.kind === "outdoor" ? outdoorStatus : null;

  // 混雑状況の投稿と施設の利用(施設利用予定)を、デザインどおり 1 つの表に新しい順で並べる
  const buildingRows: PostRow[] = shownBuildingStatus
    ? [
        ...(filter === "use_plan" ? [] : shownBuildingStatus.congestion_posts).map(
          (post): PostRow => ({
            key: `congestion:${post.facility_id}:${post.user_id}`,
            at: post.selected_at,
            author: post.user_display_name ?? `ユーザー #${post.user_id}`,
            place: placeLabel(post.facility_name, post.floor_number),
            status: <span className={levelPillClass(post.level)}>{post.level_label}</span>,
            comment: null,
            onDelete: () => void handleDeleteCongestion(post.facility_id, post.user_id),
            deleteLabel: `${post.facility_name} の混雑状況の投稿を削除`,
          }),
        ),
        ...(filter === "congestion" ? [] : shownBuildingStatus.use_plans).map(usePlanRow),
      ].sort((a, b) => b.at.localeCompare(a.at))
    : [];
  const outdoorRows: PostRow[] = shownOutdoorStatus
    ? shownOutdoorStatus.use_plans.map(usePlanRow)
    : [];

  function usePlanRow(plan: FacilityUsePlanItem): PostRow {
    return {
      key: `use_plan:${plan.use_plan_id}`,
      at: plan.posted_at,
      author: plan.author_display_name ?? `ユーザー #${plan.author_id}`,
      place: placeLabel(plan.facility_name, plan.floor_number),
      status: <span className="pl n">{formatTimeRange(plan.starts_at, plan.ends_at)}</span>,
      comment: plan.comment,
      onDelete: () => void handleDeleteUsePlan(plan.use_plan_id),
      deleteLabel: `${plan.facility_name} の施設利用予定を削除`,
    };
  }

  return (
    <>
      <div className="row sp">
        <h1>学内マップ（施設状況）</h1>
        <span className="mut">建物か屋外を選ぶと、その場所の施設状況を表示します</span>
      </div>

      {message && <DoneBanner>{message}</DoneBanner>}
      {error && <ErrorBanner>{error}</ErrorBanner>}

      <div className="two map-two">
        <div className="mapc" role="group" aria-label="学内マップ">
          {loadingBuildings && <p className="loading map-loading">読み込み中...</p>}
          {buildings.map((b, i) => {
            const pos = parseMapPosition(b.map_position) ?? fallbackMapPosition(i);
            const on = selection.kind === "building" && selection.id === b.building_id;
            return (
              <button
                key={b.building_id}
                type="button"
                className={on ? "bld on" : "bld"}
                aria-pressed={on}
                style={{
                  left: `calc(20px + (100% - 40px - 96px) * ${pos.x / 100})`,
                  top: `calc(20px + (100% - 20px - 96px - 80px) * ${pos.y / 100})`,
                }}
                onClick={() => void handleSelectBuilding(b.building_id)}
              >
                {b.building_name}
              </button>
            );
          })}
          <button
            type="button"
            className={selection.kind === "outdoor" ? "bld out on" : "bld out"}
            aria-pressed={selection.kind === "outdoor"}
            onClick={() => void handleSelectOutdoor()}
          >
            屋外
          </button>
        </div>

        <div className="rt">
          {selection.kind === "none" && (
            <p className="mut" style={{ fontSize: 14 }}>
              左のマップから建物か「屋外」を選んでください。
            </p>
          )}
          {loadingStatus && <p className="loading">読み込み中...</p>}

          {shownBuildingStatus && (
            <>
              <div className="row sp">
                <div className="row" style={{ gap: 12 }}>
                  <div className="b" style={{ fontSize: 17 }}>
                    {shownBuildingStatus.building.building_name}の施設状況
                  </div>
                  <span className="mut">
                    直近1時間の施設利用予定 {shownBuildingStatus.recent_use_plan_count_1h}件
                  </span>
                </div>
                <div className="chips" role="tablist" aria-label="表示する投稿の種類">
                  {(
                    [
                      { key: "all", label: "すべて" },
                      { key: "congestion", label: "混雑状況" },
                      { key: "use_plan", label: "施設の利用" },
                    ] as const
                  ).map((tab) => (
                    <button
                      key={tab.key}
                      type="button"
                      role="tab"
                      aria-selected={filter === tab.key}
                      className={filter === tab.key ? "on" : undefined}
                      onClick={() => setFilter(tab.key)}
                    >
                      {tab.label}
                    </button>
                  ))}
                </div>
              </div>

              {shownBuildingStatus.shared_facilities.length === 0 ? (
                <p className="mut" style={{ margin: 0 }}>
                  この建物に共有施設はありません。
                </p>
              ) : (
                <div className="cz">
                  {shownBuildingStatus.shared_facilities.map((sf) => (
                    <div key={sf.facility_id} className="card">
                      <div className="row sp">
                        <b>
                          {sf.facility_name}
                          {sf.floor_number != null && (
                            <span className="mut fl-floor">{sf.floor_number}F</span>
                          )}
                        </b>
                        <span className={levelPillClass(sf.congestion.current_level)}>
                          {sf.congestion.current_level_label ?? "未集計"}
                        </span>
                      </div>
                      <div className="bar">
                        <i style={levelBarStyle(sf.congestion.current_level)} />
                      </div>
                      <span className="mut">直近15分の投稿 {sf.congestion.total_votes}件</span>
                    </div>
                  ))}
                </div>
              )}

              <PostTable
                rows={buildingRows}
                statusHeading="状況"
                deletingKey={deletingKey}
                emptyText={
                  filter === "congestion"
                    ? "直近15分の混雑状況の投稿はありません。"
                    : filter === "use_plan"
                      ? "施設の利用の投稿はありません。"
                      : "この建物の投稿はありません。"
                }
              />
            </>
          )}

          {shownOutdoorStatus && (
            <>
              <div className="row" style={{ gap: 12 }}>
                <div className="b" style={{ fontSize: 17 }}>
                  屋外の施設状況
                </div>
                <span className="mut">
                  場所:{" "}
                  {shownOutdoorStatus.facilities.length > 0
                    ? shownOutdoorStatus.facilities.map((f) => f.facility_name).join("・")
                    : "登録なし"}
                </span>
              </div>
              <PostTable
                rows={outdoorRows}
                statusHeading="利用時間"
                deletingKey={deletingKey}
                emptyText="屋外の施設利用予定はありません。"
              />
            </>
          )}
        </div>
      </div>
    </>
  );
}

type PostRow = {
  key: string;
  at: string;
  author: string;
  place: string;
  status: ReactNode;
  comment: string | null;
  onDelete: () => void;
  deleteLabel: string;
};

function PostTable({
  rows,
  statusHeading,
  deletingKey,
  emptyText,
}: {
  rows: PostRow[];
  statusHeading: string;
  deletingKey: string | null;
  emptyText: string;
}) {
  return (
    <div className="card tbl map-tbl">
      <table>
        <thead>
          <tr>
            <th>投稿者</th>
            <th>場所</th>
            <th>{statusHeading}</th>
            <th>ひとこと</th>
            <th>日時</th>
            <th></th>
          </tr>
        </thead>
        <tbody>
          {rows.length === 0 ? (
            <tr>
              <td colSpan={6} className="empty">
                {emptyText}
              </td>
            </tr>
          ) : (
            rows.map((row) => (
              <tr key={row.key}>
                <td className="nw">{row.author}</td>
                <td className="nw">{row.place}</td>
                <td>{row.status}</td>
                <td className={row.comment ? undefined : "mut"}>{row.comment || "—"}</td>
                <td className="mut nw" title={formatDateTime(row.at)}>
                  {formatAgo(row.at)}
                </td>
                <td>
                  <button
                    type="button"
                    className="btn d m nw"
                    title={row.deleteLabel}
                    disabled={deletingKey === row.key}
                    onClick={row.onDelete}
                  >
                    {deletingKey === row.key ? "削除中..." : "削除"}
                  </button>
                </td>
              </tr>
            ))
          )}
        </tbody>
      </table>
    </div>
  );
}

function placeLabel(name: string, floor: number | null): string {
  return floor != null ? `${name} ${floor}F` : name;
}

/** 混雑度のバッジ: 1 空いている = 緑、2 やや混雑 = 黄、3 混雑 = 赤、未集計 = 灰(P2-Admin-Map) */
function levelPillClass(level: number | null): string {
  return level === 1 ? "pl g" : level === 2 ? "pl y" : level === 3 ? "pl r" : "pl n";
}

function levelBarStyle(level: number | null): CSSProperties {
  if (level === 1) return { width: "25%", background: "#2F9E5B" };
  if (level === 2) return { width: "60%", background: "#F5B800" };
  if (level === 3) return { width: "90%", background: "#D93A26" };
  return { width: 0 };
}
