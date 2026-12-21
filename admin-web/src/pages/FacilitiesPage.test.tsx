import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { FacilitiesPage } from "./FacilitiesPage";

describe("FacilitiesPage (sd37)", () => {
  it("建物選択・種類絞り込み・混雑状況と利用予定の削除・屋外表示が一貫して動く", async () => {
    const fetchMock = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
      const url = String(input);
      const method = init?.method ?? "GET";

      if (url.endsWith("/admin/facilities/buildings") && method === "GET") {
        return new Response(
          JSON.stringify({
            buildings: [{ building_id: 1, building_name: "3号館", map_position: "x:65,y:55" }],
          }),
        );
      }
      if (url.endsWith("/admin/facilities/buildings/1/status") && method === "GET") {
        return new Response(
          JSON.stringify({
            building: { building_id: 1, building_name: "3号館", map_position: "x:65,y:55" },
            shared_facilities: [
              {
                facility_id: 10,
                facility_name: "図書館",
                floor_number: 4,
                congestion: {
                  facility_id: 10,
                  current_level: 3,
                  current_level_label: "混雑",
                  empty_count: 0,
                  moderate_count: 0,
                  crowded_count: 1,
                  total_votes: 1,
                  my_level: null,
                },
              },
            ],
            congestion_posts: [
              {
                facility_id: 10,
                facility_name: "図書館",
                floor_number: 4,
                user_id: 42,
                user_display_name: "学生太郎",
                level: 3,
                level_label: "混雑",
                selected_at: "2026-12-17T12:00:00Z",
              },
            ],
            use_plans: [
              {
                use_plan_id: 100,
                facility_id: 11,
                facility_name: "305",
                building_id: 1,
                floor_number: 3,
                author_id: 42,
                author_display_name: "学生太郎",
                starts_at: "2026-12-17T13:00:00Z",
                ends_at: "2026-12-17T15:00:00Z",
                comment: "勉強会",
                posted_at: "2026-12-17T11:50:00Z",
                is_mine: false,
              },
            ],
            recent_use_plan_count_1h: 1,
          }),
        );
      }
      if (url.endsWith("/admin/facilities/10/congestion/42") && method === "DELETE") {
        return new Response(
          JSON.stringify({
            deleted_kind: "congestion",
            shared_facilities: [
              {
                facility_id: 10,
                facility_name: "図書館",
                floor_number: 4,
                congestion: {
                  facility_id: 10,
                  current_level: null,
                  current_level_label: null,
                  empty_count: 0,
                  moderate_count: 0,
                  crowded_count: 0,
                  total_votes: 0,
                  my_level: null,
                },
              },
            ],
            recent_use_plan_count_1h: 1,
          }),
        );
      }
      if (url.endsWith("/admin/facilities/use-plans/100") && method === "DELETE") {
        return new Response(
          JSON.stringify({
            deleted_kind: "use_plan",
            shared_facilities: [],
            recent_use_plan_count_1h: 0,
          }),
        );
      }
      if (url.endsWith("/admin/facilities/outdoor/status") && method === "GET") {
        return new Response(
          JSON.stringify({
            facilities: [
              {
                facility_id: 30,
                building_id: null,
                floor_number: null,
                facility_name: "中央広場",
                facility_kind: 1,
              },
            ],
            use_plans: [
              {
                use_plan_id: 200,
                facility_id: 30,
                facility_name: "中央広場",
                building_id: null,
                floor_number: null,
                author_id: 42,
                author_display_name: "学生太郎",
                starts_at: "2026-12-17T13:00:00Z",
                ends_at: "2026-12-17T14:00:00Z",
                comment: "屋外ランチ",
                posted_at: "2026-12-17T11:55:00Z",
                is_mine: false,
              },
            ],
            recent_use_plan_count_1h: 1,
          }),
        );
      }
      return new Response(JSON.stringify({ error: "not found" }), { status: 404 });
    });
    vi.stubGlobal("fetch", fetchMock);

    render(<FacilitiesPage />);

    // 建物一覧が表示され、3号館を押すと状況が表示される
    const buildingBtn = await screen.findByRole("button", { name: "3号館" });
    fireEvent.click(buildingBtn);

    // 見出しはデザイン(P2-Admin-Map)どおり「3号館の施設状況」
    expect(await screen.findByText("3号館の施設状況")).toBeInTheDocument();
    expect(screen.getByText("勉強会")).toBeInTheDocument();

    // 種類タブの切り替え(sd37-19〜20)
    fireEvent.click(screen.getByRole("tab", { name: /混雑状況/ }));
    expect(screen.queryByText("勉強会")).not.toBeInTheDocument();

    // 混雑状況の削除(sd37-21〜38)
    fireEvent.click(screen.getByRole("button", { name: "削除" }));
    expect(await screen.findByText("混雑状況の投稿を削除しました。")).toBeInTheDocument();
    expect(screen.getByText("未集計")).toBeInTheDocument();

    // 施設利用予定タブに戻して削除
    // 種類の名前はデザインどおり「施設の利用」
    fireEvent.click(screen.getByRole("tab", { name: /施設の利用/ }));
    expect(screen.getByText("勉強会")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "削除" }));
    expect(await screen.findByText("施設利用予定を削除しました。")).toBeInTheDocument();
    expect(screen.getByText("直近1時間の施設利用予定 0件")).toBeInTheDocument();

    // 屋外ボタンを押して屋外の状況を見る
    fireEvent.click(screen.getByRole("button", { name: "屋外" }));
    expect(await screen.findByText("屋外の施設状況")).toBeInTheDocument();
    expect(screen.getByText("屋外ランチ")).toBeInTheDocument();
    await waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(5));
  });
});
