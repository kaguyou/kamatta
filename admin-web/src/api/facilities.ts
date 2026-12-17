// sd37 学内マップ（施設状況）画面の API クライアント
import { apiRequest } from "./client";

export type Building = {
  building_id: number;
  building_name: string;
  map_position: string;
};

export type Facility = {
  facility_id: number;
  building_id: number | null;
  floor_number: number | null;
  facility_name: string;
  facility_kind: number;
};

export type CongestionSummary = {
  facility_id: number;
  current_level: number | null;
  current_level_label: string | null;
  empty_count: number;
  moderate_count: number;
  crowded_count: number;
  total_votes: number;
  my_level: number | null;
};

export type SharedFacilityWithCongestion = {
  facility_id: number;
  facility_name: string;
  floor_number: number | null;
  congestion: CongestionSummary;
};

export type AdminCongestionPostItem = {
  facility_id: number;
  facility_name: string;
  floor_number: number | null;
  user_id: number;
  user_display_name: string | null;
  level: number;
  level_label: string;
  selected_at: string;
};

export type FacilityUsePlanItem = {
  use_plan_id: number;
  facility_id: number;
  facility_name: string;
  building_id: number | null;
  floor_number: number | null;
  author_id: number;
  author_display_name: string | null;
  starts_at: string;
  ends_at: string;
  comment: string;
  posted_at: string;
  is_mine: boolean;
};

export type AdminBuildingFacilityStatus = {
  building: Building;
  shared_facilities: SharedFacilityWithCongestion[];
  congestion_posts: AdminCongestionPostItem[];
  use_plans: FacilityUsePlanItem[];
  recent_use_plan_count_1h: number;
};

export type AdminOutdoorFacilityStatus = {
  facilities: Facility[];
  use_plans: FacilityUsePlanItem[];
  recent_use_plan_count_1h: number;
};

export type AdminDeleteFacilityPostOutcome = {
  deleted_kind: "congestion" | "use_plan";
  shared_facilities: SharedFacilityWithCongestion[];
  recent_use_plan_count_1h: number;
};

export async function fetchAdminFacilityBuildings(): Promise<Building[]> {
  const data = await apiRequest<{ buildings: Building[] }>("/admin/facilities/buildings");
  return data.buildings;
}

export async function fetchAdminBuildingStatus(
  buildingId: number,
): Promise<AdminBuildingFacilityStatus> {
  return apiRequest<AdminBuildingFacilityStatus>(
    `/admin/facilities/buildings/${buildingId}/status`,
  );
}

export async function fetchAdminOutdoorStatus(): Promise<AdminOutdoorFacilityStatus> {
  return apiRequest<AdminOutdoorFacilityStatus>("/admin/facilities/outdoor/status");
}

export async function deleteAdminCongestionPost(
  facilityId: number,
  userId: number,
): Promise<AdminDeleteFacilityPostOutcome> {
  return apiRequest<AdminDeleteFacilityPostOutcome>(
    `/admin/facilities/${facilityId}/congestion/${userId}`,
    { method: "DELETE" },
  );
}

export async function deleteAdminUsePlan(
  usePlanId: number,
): Promise<AdminDeleteFacilityPostOutcome> {
  return apiRequest<AdminDeleteFacilityPostOutcome>(`/admin/facilities/use-plans/${usePlanId}`, {
    method: "DELETE",
  });
}
