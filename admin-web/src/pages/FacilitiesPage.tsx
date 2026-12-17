// sd37 学内マップ（施設状況）画面
import { useCallback, useEffect, useState } from "react";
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
} from "../api/facilities";
import { formatDateTime } from "../routes";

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

  return (
    <section>
      <h2>学内マップ（施設状況）</h2>
      <p className="muted">
        建物または屋外を選ぶと、直近15分の混雑状況と施設利用予定を確認・削除できます。
      </p>

      {error && (
        <p role="alert" className="alert-error">
          {error}
        </p>
      )}
      {message && (
        <p role="status" className="alert-info">
          {message}
        </p>
      )}

      {loadingBuildings ? (
        <p>建物一覧を読み込み中...</p>
      ) : (
        <div className="tab-bar" role="group" aria-label="建物と屋外の選択">
          {buildings.map((b) => {
            const active = selection.kind === "building" && selection.id === b.building_id;
            return (
              <button
                key={b.building_id}
                type="button"
                className={active ? "tab-button active" : "tab-button"}
                onClick={() => handleSelectBuilding(b.building_id)}
              >
                {b.building_name}
              </button>
            );
          })}
          <button
            type="button"
            className={selection.kind === "outdoor" ? "tab-button active" : "tab-button"}
            onClick={handleSelectOutdoor}
          >
            屋外
          </button>
        </div>
      )}

      {loadingStatus && <p>施設状況を読み込み中...</p>}

      {!loadingStatus && selection.kind === "none" && (
        <div className="card">
          <p className="muted">上のボタンから建物または「屋外」を選択してください。</p>
        </div>
      )}

      {!loadingStatus && buildingStatus && (
        <div>
          <div className="card" style={{ marginBottom: 16 }}>
            <h3>{buildingStatus.building.building_name} の状況</h3>
            <p>
              直近1時間の施設利用予定投稿数:{" "}
              <strong>{buildingStatus.recent_use_plan_count_1h} 件</strong>
            </p>
            <h4>共有施設の混雑集計（直近15分）</h4>
            {buildingStatus.shared_facilities.length === 0 ? (
              <p className="muted">この建物に共有施設はありません。</p>
            ) : (
              <table className="data-table">
                <thead>
                  <tr>
                    <th>施設名</th>
                    <th>階</th>
                    <th>現在の混雑度</th>
                    <th>内訳（空いている / やや混雑 / 混雑）</th>
                  </tr>
                </thead>
                <tbody>
                  {buildingStatus.shared_facilities.map((sf) => (
                    <tr key={sf.facility_id}>
                      <td>{sf.facility_name}</td>
                      <td>{sf.floor_number != null ? `${sf.floor_number}F` : "—"}</td>
                      <td>
                        <span className="badge badge-pending">
                          {sf.congestion.current_level_label ?? "未集計"}
                        </span>{" "}
                        ({sf.congestion.total_votes}件)
                      </td>
                      <td>
                        {sf.congestion.empty_count} / {sf.congestion.moderate_count} /{" "}
                        {sf.congestion.crowded_count}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
          </div>

          {/* sd37-19〜20: 種類の絞り込み */}
          <div className="tab-bar" role="tablist" aria-label="表示する投稿の種類">
            <button
              type="button"
              role="tab"
              aria-selected={filter === "all"}
              className={filter === "all" ? "tab-button active" : "tab-button"}
              onClick={() => setFilter("all")}
            >
              すべて
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={filter === "congestion"}
              className={filter === "congestion" ? "tab-button active" : "tab-button"}
              onClick={() => setFilter("congestion")}
            >
              混雑状況 ({buildingStatus.congestion_posts.length})
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={filter === "use_plan"}
              className={filter === "use_plan" ? "tab-button active" : "tab-button"}
              onClick={() => setFilter("use_plan")}
            >
              施設利用予定 ({buildingStatus.use_plans.length})
            </button>
          </div>

          {(filter === "all" || filter === "congestion") && (
            <div style={{ marginBottom: 20 }}>
              <h4>混雑状況の投稿（直近15分）</h4>
              <table className="data-table">
                <thead>
                  <tr>
                    <th>施設</th>
                    <th>選択者</th>
                    <th>混雑度</th>
                    <th>選択日時</th>
                    <th>操作</th>
                  </tr>
                </thead>
                <tbody>
                  {buildingStatus.congestion_posts.length === 0 ? (
                    <tr>
                      <td colSpan={5} className="empty-cell">
                        直近15分の混雑状況の投稿はありません。
                      </td>
                    </tr>
                  ) : (
                    buildingStatus.congestion_posts.map((post) => {
                      const key = `congestion:${post.facility_id}:${post.user_id}`;
                      return (
                        <tr key={key}>
                          <td>
                            {post.facility_name}
                            {post.floor_number != null ? ` (${post.floor_number}F)` : ""}
                          </td>
                          <td>
                            {post.user_display_name ?? "ユーザー"} (ID: {post.user_id})
                          </td>
                          <td>{post.level_label}</td>
                          <td>{formatDateTime(post.selected_at)}</td>
                          <td>
                            <button
                              type="button"
                              className="btn-danger"
                              disabled={deletingKey === key}
                              onClick={() => handleDeleteCongestion(post.facility_id, post.user_id)}
                            >
                              {deletingKey === key ? "削除中..." : "削除"}
                            </button>
                          </td>
                        </tr>
                      );
                    })
                  )}
                </tbody>
              </table>
            </div>
          )}

          {(filter === "all" || filter === "use_plan") && (
            <div>
              <h4>施設利用予定</h4>
              <table className="data-table">
                <thead>
                  <tr>
                    <th>施設</th>
                    <th>投稿者</th>
                    <th>利用時間</th>
                    <th>ひとこと</th>
                    <th>投稿日時</th>
                    <th>操作</th>
                  </tr>
                </thead>
                <tbody>
                  {buildingStatus.use_plans.length === 0 ? (
                    <tr>
                      <td colSpan={6} className="empty-cell">
                        施設利用予定の投稿はありません。
                      </td>
                    </tr>
                  ) : (
                    buildingStatus.use_plans.map((plan) => {
                      const key = `use_plan:${plan.use_plan_id}`;
                      return (
                        <tr key={plan.use_plan_id}>
                          <td>
                            {plan.facility_name}
                            {plan.floor_number != null ? ` (${plan.floor_number}F)` : ""}
                          </td>
                          <td>
                            {plan.author_display_name ?? "ユーザー"} (ID: {plan.author_id})
                          </td>
                          <td>
                            {formatDateTime(plan.starts_at)} 〜 {formatDateTime(plan.ends_at)}
                          </td>
                          <td>{plan.comment}</td>
                          <td>{formatDateTime(plan.posted_at)}</td>
                          <td>
                            <button
                              type="button"
                              className="btn-danger"
                              disabled={deletingKey === key}
                              onClick={() => handleDeleteUsePlan(plan.use_plan_id)}
                            >
                              {deletingKey === key ? "削除中..." : "削除"}
                            </button>
                          </td>
                        </tr>
                      );
                    })
                  )}
                </tbody>
              </table>
            </div>
          )}
        </div>
      )}

      {!loadingStatus && outdoorStatus && (
        <div>
          <div className="card" style={{ marginBottom: 16 }}>
            <h3>屋外の施設状況</h3>
            <p>
              直近1時間の施設利用予定投稿数:{" "}
              <strong>{outdoorStatus.recent_use_plan_count_1h} 件</strong>
            </p>
            <p className="muted">
              対象施設:{" "}
              {outdoorStatus.facilities.length > 0
                ? outdoorStatus.facilities.map((f) => f.facility_name).join(" / ")
                : "登録なし"}
            </p>
          </div>
          <h4>屋外の施設利用予定</h4>
          <table className="data-table">
            <thead>
              <tr>
                <th>施設</th>
                <th>投稿者</th>
                <th>利用時間</th>
                <th>ひとこと</th>
                <th>投稿日時</th>
                <th>操作</th>
              </tr>
            </thead>
            <tbody>
              {outdoorStatus.use_plans.length === 0 ? (
                <tr>
                  <td colSpan={6} className="empty-cell">
                    屋外の施設利用予定はありません。
                  </td>
                </tr>
              ) : (
                outdoorStatus.use_plans.map((plan) => {
                  const key = `use_plan:${plan.use_plan_id}`;
                  return (
                    <tr key={plan.use_plan_id}>
                      <td>{plan.facility_name}</td>
                      <td>
                        {plan.author_display_name ?? "ユーザー"} (ID: {plan.author_id})
                      </td>
                      <td>
                        {formatDateTime(plan.starts_at)} 〜 {formatDateTime(plan.ends_at)}
                      </td>
                      <td>{plan.comment}</td>
                      <td>{formatDateTime(plan.posted_at)}</td>
                      <td>
                        <button
                          type="button"
                          className="btn-danger"
                          disabled={deletingKey === key}
                          onClick={() => handleDeleteUsePlan(plan.use_plan_id)}
                        >
                          {deletingKey === key ? "削除中..." : "削除"}
                        </button>
                      </td>
                    </tr>
                  );
                })
              )}
            </tbody>
          </table>
        </div>
      )}
    </section>
  );
}
