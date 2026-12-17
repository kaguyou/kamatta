import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { AdminEventCalendarPage } from "./AdminEventCalendarPage";
import { AdminEventsPage } from "./AdminEventsPage";

describe("AdminEventsPage (sd36 読み取り専用)", () => {
  it("イベント一覧・状態絞り込み・通報バッジ・詳細表示が動き、削除ボタンは出さない", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL) => {
        const url = String(input);
        if (url.endsWith("/admin/events/100")) {
          return new Response(
            JSON.stringify({
              event_id: 100,
              event_title: "12月LT大会",
              organizer_id: 5,
              organizer_display_name: "ITサークル",
              starts_at: "2026-12-20T05:00:00Z",
              ends_at: "2026-12-20T07:00:00Z",
              doors_open_at: null,
              entry_deadline: null,
              venue_type: 1,
              place_display: "3号館 1F 大ホール",
              visibility: 2,
              visibility_department_names: ["情報処理科"],
              has_capacity: true,
              capacity: 50,
              participant_count: 12,
              description: "LT 発表会です",
              event_status: 1,
              display_status: "upcoming",
              cancel_reason: null,
              canceled_at: null,
              like_count: 3,
              share_count: 1,
              posted_at: "2026-12-10T00:00:00Z",
              report_count: 2,
              pending_report_count: 1,
            }),
          );
        }
        return new Response(
          JSON.stringify({
            events: [
              {
                event_id: 100,
                event_title: "12月LT大会",
                organizer_id: 5,
                organizer_display_name: "ITサークル",
                starts_at: "2026-12-20T05:00:00Z",
                ends_at: "2026-12-20T07:00:00Z",
                venue_type: 1,
                place_display: "3号館 1F 大ホール",
                visibility: 2,
                has_capacity: true,
                capacity: 50,
                participant_count: 12,
                event_status: 1,
                display_status: "upcoming",
                cancel_reason: null,
                report_count: 2,
                pending_report_count: 1,
              },
            ],
          }),
        );
      }),
    );

    render(<AdminEventsPage />);

    expect(await screen.findByText("12月LT大会")).toBeInTheDocument();
    expect(screen.getByText("通報 2 件")).toBeInTheDocument();
    expect(screen.getByText("12 / 50 名")).toBeInTheDocument();
    // 読み取り専用(sd40 未接続)なので削除ボタンは無い
    expect(screen.queryByRole("button", { name: "削除" })).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "詳細" }));
    expect(await screen.findByRole("dialog", { name: "イベント詳細" })).toBeInTheDocument();
    expect(screen.getByText("LT 発表会です")).toBeInTheDocument();
  });
});

describe("AdminEventCalendarPage (sd38 読み取り専用)", () => {
  it("月切り替え・通報あり赤表示・中止取り消し線・日付選択の右側一覧が動く", async () => {
    const requestedMonths: string[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL) => {
        const url = String(input);
        requestedMonths.push(url);
        return new Response(
          JSON.stringify({
            year: 2026,
            month: 12,
            events: [
              {
                event_id: 100,
                event_title: "通報イベント",
                organizer_id: 5,
                organizer_display_name: "ITサークル",
                starts_at: "2026-12-20T05:00:00Z",
                ends_at: "2026-12-20T07:00:00Z",
                venue_type: 1,
                place_display: "3号館 1F 大ホール",
                event_status: 1,
                display_status: "upcoming",
                cancel_reason: null,
                report_count: 1,
                pending_report_count: 1,
              },
              {
                event_id: 101,
                event_title: "中止イベント",
                organizer_id: 5,
                organizer_display_name: "実行委",
                starts_at: "2026-12-20T08:00:00Z",
                ends_at: "2026-12-20T09:00:00Z",
                venue_type: 2,
                place_display: "蒲田駅前",
                event_status: 2,
                display_status: "canceled",
                cancel_reason: "悪天候",
                report_count: 0,
                pending_report_count: 0,
              },
            ],
          }),
        );
      }),
    );

    render(<AdminEventCalendarPage initialYear={2026} initialMonth={12} />);

    expect(await screen.findByText("通報イベント")).toBeInTheDocument();
    expect(screen.getByText("通報イベント")).toHaveClass("calendar-event-reported");
    expect(screen.getByText("【中止】中止イベント")).toHaveClass("calendar-event-canceled");

    // 日付を押すと右側にその日のイベント一覧が出る
    fireEvent.click(screen.getByRole("button", { name: "2026年12月20日" }));
    expect(screen.getByText("2026-12-20 のイベント")).toBeInTheDocument();
    expect(screen.getByText("通報 1 件")).toBeInTheDocument();

    // 次の月ボタンで 2027年1月 を取得する
    fireEvent.click(screen.getByRole("button", { name: "次の月" }));
    await waitFor(() =>
      expect(requestedMonths.some((u) => u.includes("year=2027&month=1"))).toBe(true),
    );
  });
});
