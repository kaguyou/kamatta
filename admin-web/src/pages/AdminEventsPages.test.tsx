import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { AdminEventCalendarPage } from "./AdminEventCalendarPage";
import { AdminEventsPage } from "./AdminEventsPage";

const sampleEventListItem = {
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
};

const sampleEventDetail = {
  ...sampleEventListItem,
  doors_open_at: null,
  entry_deadline: null,
  visibility_department_names: ["情報処理科"],
  description: "LT 発表会です",
  canceled_at: null,
  like_count: 3,
  share_count: 1,
  posted_at: "2026-12-10T00:00:00Z",
};

describe("AdminEventsPage (sd36)", () => {
  beforeEach(() => {
    vi.spyOn(window, "confirm").mockReturnValue(true);
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("イベント一覧・通報バッジ・詳細表示と、sd40 による削除が動く", async () => {
    const calls: string[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        const method = init?.method ?? "GET";
        calls.push(`${method} ${url}`);
        if (method === "DELETE" && url.endsWith("/events/100")) {
          return new Response(JSON.stringify({ event_id: 100, status: "deleted" }));
        }
        if (url.endsWith("/admin/events/100")) {
          return new Response(JSON.stringify(sampleEventDetail));
        }
        return new Response(JSON.stringify({ events: [sampleEventListItem] }));
      }),
    );

    render(<AdminEventsPage />);

    expect(await screen.findByText("12月LT大会")).toBeInTheDocument();
    // 件数・人数の書き方はデザイン(P2-Admin-Events)の「通報 1件」「56 / 60人」
    expect(screen.getByText("通報 2件")).toBeInTheDocument();
    expect(screen.getByText("12 / 50人")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "詳細" }));
    expect(await screen.findByRole("dialog", { name: "イベント詳細" })).toBeInTheDocument();
    expect(screen.getByText("LT 発表会です")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "閉じる" }));

    fireEvent.click(screen.getByRole("button", { name: "削除" }));
    expect(await screen.findByRole("status")).toHaveTextContent(
      "イベント「12月LT大会」を削除しました",
    );
    expect(screen.queryByText("12月LT大会")).not.toBeInTheDocument();
    expect(calls).toContain("DELETE /api/events/100");
  });

  it("検索欄の虫眼鏡のボタンを押すと、入れた言葉で絞り込む", async () => {
    const listUrls: string[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL) => {
        const url = String(input);
        listUrls.push(url);
        const events = url.includes("q=") ? [] : [sampleEventListItem];
        return new Response(JSON.stringify({ events }));
      }),
    );

    render(<AdminEventsPage />);
    expect(await screen.findByText("12月LT大会")).toBeInTheDocument();

    fireEvent.change(screen.getByRole("textbox", { name: "イベント検索" }), {
      target: { value: "読書会" },
    });
    fireEvent.click(screen.getByRole("button", { name: "検索" }));

    await waitFor(() => expect(screen.queryByText("12月LT大会")).not.toBeInTheDocument());
    expect(listUrls).toHaveLength(2);
    expect(listUrls[1]).toBe(`/api/admin/events?status=all&q=${encodeURIComponent("読書会")}`);
  });

  it("詳細モーダルからも sd40 で削除でき、モーダルを閉じて一覧から消す", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        const method = init?.method ?? "GET";
        if (method === "DELETE" && url.endsWith("/events/100")) {
          return new Response(JSON.stringify({ event_id: 100, status: "deleted" }));
        }
        if (url.endsWith("/admin/events/100")) {
          return new Response(JSON.stringify(sampleEventDetail));
        }
        return new Response(JSON.stringify({ events: [sampleEventListItem] }));
      }),
    );

    render(<AdminEventsPage />);
    expect(await screen.findByText("12月LT大会")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "詳細" }));
    expect(await screen.findByRole("dialog", { name: "イベント詳細" })).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "このイベントを削除" }));
    expect(await screen.findByRole("status")).toHaveTextContent(
      "イベント「12月LT大会」を削除しました",
    );
    expect(screen.queryByRole("dialog", { name: "イベント詳細" })).not.toBeInTheDocument();
    expect(screen.queryByText("12月LT大会")).not.toBeInTheDocument();
  });

  it("削除が 404(既に削除済み)のときはエラー表示して一覧を再取得する", async () => {
    let listCalls = 0;
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        if (init?.method === "DELETE" && url.endsWith("/events/100")) {
          return new Response(JSON.stringify({ error: "見つからない" }), { status: 404 });
        }
        listCalls += 1;
        return new Response(
          JSON.stringify({ events: listCalls === 1 ? [sampleEventListItem] : [] }),
        );
      }),
    );

    render(<AdminEventsPage />);
    expect(await screen.findByText("12月LT大会")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "削除" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "イベントを削除できませんでした: 見つからない",
    );
    await waitFor(() => expect(listCalls).toBe(2));
  });

  it("削除が API エラー(500)のときはエラー表示し一覧を残す", async () => {
    let listCalls = 0;
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        if (init?.method === "DELETE" && url.endsWith("/events/100")) {
          return new Response(JSON.stringify({ error: "削除に失敗しました" }), { status: 500 });
        }
        listCalls += 1;
        return new Response(JSON.stringify({ events: [sampleEventListItem] }));
      }),
    );

    render(<AdminEventsPage />);
    expect(await screen.findByText("12月LT大会")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "削除" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "イベントを削除できませんでした: 削除に失敗しました",
    );
    expect(screen.getByText("12月LT大会")).toBeInTheDocument();
    expect(listCalls).toBe(1);
  });

  it("削除確認でキャンセルすると DELETE を送らない", async () => {
    const confirmSpy = vi.spyOn(window, "confirm").mockReturnValue(false);
    const calls: string[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        const method = init?.method ?? "GET";
        calls.push(`${method} ${url}`);
        return new Response(JSON.stringify({ events: [sampleEventListItem] }));
      }),
    );

    render(<AdminEventsPage />);
    expect(await screen.findByText("12月LT大会")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "削除" }));
    expect(confirmSpy).toHaveBeenCalledTimes(1);
    expect(confirmSpy.mock.calls[0][0]).toContain("12月LT大会");
    expect(confirmSpy.mock.calls[0][0]).toContain("中止のお知らせ");
    expect(confirmSpy.mock.calls[0][0]).toContain("元に戻せません");
    expect(calls.some((c) => c.startsWith("DELETE "))).toBe(false);
    expect(screen.getByText("12月LT大会")).toBeInTheDocument();
  });

  it("削除中に 401 が返ったら onUnauthorized を呼ぶ", async () => {
    const onUnauthorized = vi.fn();
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        if (init?.method === "DELETE" && url.endsWith("/events/100")) {
          return new Response(JSON.stringify({ error: "認証が必要です" }), { status: 401 });
        }
        return new Response(JSON.stringify({ events: [sampleEventListItem] }));
      }),
    );

    render(<AdminEventsPage onUnauthorized={onUnauthorized} />);
    expect(await screen.findByText("12月LT大会")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "削除" }));
    await waitFor(() => expect(onUnauthorized).toHaveBeenCalledTimes(1));
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });
});

describe("AdminEventCalendarPage (sd38)", () => {
  beforeEach(() => {
    vi.spyOn(window, "confirm").mockReturnValue(true);
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });
  const calendarEvents = [
    {
      event_id: 100,
      event_title: "通報イベント",
      organizer_id: 5,
      organizer_display_name: "ITサークル",
      starts_at: "2026-12-20T05:00:00Z",
      ends_at: "2026-12-20T07:00:00Z",
      venue_type: 1,
      place_display: "3号館 1F 大ホール",
      has_capacity: true,
      capacity: 50,
      participant_count: 12,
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
      has_capacity: false,
      capacity: null,
      participant_count: 3,
      event_status: 2,
      display_status: "canceled",
      cancel_reason: "悪天候",
      report_count: 0,
      pending_report_count: 0,
    },
  ];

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
            events: calendarEvents,
          }),
        );
      }),
    );

    render(<AdminEventCalendarPage initialYear={2026} initialMonth={12} />);

    expect(await screen.findByText("通報イベント")).toBeInTheDocument();
    // デザイン(P2-Admin-Calendar)どおり、通報ありは赤の札(.ec.r)、中止は「中止」の印と取り消し線(.ec.x)
    expect(screen.getByText("通報イベント")).toHaveClass("ec", "r");
    const canceledChip = screen.getByText("中止イベント");
    expect(canceledChip.tagName).toBe("S");
    expect(canceledChip.closest(".ec")).toHaveClass("x");

    // 日付を押すと右側にその日のイベント一覧が出る(マスの名前はデザインどおり「12月20日、…」)
    fireEvent.click(screen.getByRole("button", { name: /^12月20日/ }));
    expect(screen.getByText("12月20日（日）のイベント")).toBeInTheDocument();
    expect(screen.getByText("通報 1件")).toBeInTheDocument();
    expect(screen.getByText("主催：ITサークル · 12 / 50人")).toBeInTheDocument();

    // 次の月ボタンで 2027年1月 を取得する
    fireEvent.click(screen.getByRole("button", { name: "次の月" }));
    await waitFor(() =>
      expect(requestedMonths.some((u) => u.includes("year=2027&month=1"))).toBe(true),
    );
  });

  it("中止で通報もあるイベントは、中止の印と通報ありの赤を両方出し、マスの名前にも両方入れる", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(
        async () =>
          new Response(
            JSON.stringify({
              year: 2026,
              month: 12,
              events: [{ ...calendarEvents[1], event_title: "中止で通報", report_count: 2 }],
            }),
          ),
      ),
    );

    render(<AdminEventCalendarPage initialYear={2026} initialMonth={12} />);

    const title = await screen.findByText("中止で通報");
    expect(title.tagName).toBe("S");
    expect(title.closest(".ec")).toHaveClass("ec", "x", "r");
    expect(
      screen.getByRole("button", { name: "12月20日、中止で通報（中止）（通報あり）" }),
    ).toBeInTheDocument();
  });

  it("選択日の一覧から sd40 で削除すると月カレンダーと右側一覧の両方から消える", async () => {
    const calls: string[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        const method = init?.method ?? "GET";
        calls.push(`${method} ${url}`);
        if (method === "DELETE" && url.endsWith("/events/100")) {
          return new Response(JSON.stringify({ event_id: 100, status: "deleted" }));
        }
        return new Response(JSON.stringify({ year: 2026, month: 12, events: calendarEvents }));
      }),
    );

    render(<AdminEventCalendarPage initialYear={2026} initialMonth={12} />);
    expect(await screen.findByText("通報イベント")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /^12月20日/ }));
    fireEvent.click(screen.getAllByRole("button", { name: "削除" })[0]);

    expect(await screen.findByRole("status")).toHaveTextContent(
      "イベント「通報イベント」を削除しました",
    );
    expect(screen.queryByText("通報イベント")).not.toBeInTheDocument();
    expect(
      within(screen.getByRole("group", { name: "月のカレンダー" })).getByText("中止イベント"),
    ).toBeInTheDocument();
    expect(calls).toContain("DELETE /api/events/100");
  });

  it("詳細モーダルからも sd40 で削除でき、モーダルを閉じてカレンダーから消す", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        const method = init?.method ?? "GET";
        if (method === "DELETE" && url.endsWith("/events/100")) {
          return new Response(JSON.stringify({ event_id: 100, status: "deleted" }));
        }
        if (url.endsWith("/admin/events/100")) {
          return new Response(
            JSON.stringify({
              ...sampleEventDetail,
              event_title: "通報イベント",
            }),
          );
        }
        return new Response(JSON.stringify({ year: 2026, month: 12, events: calendarEvents }));
      }),
    );

    render(<AdminEventCalendarPage initialYear={2026} initialMonth={12} />);
    expect(await screen.findByText("通報イベント")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /^12月20日/ }));
    fireEvent.click(screen.getAllByRole("button", { name: "詳細" })[0]);
    expect(await screen.findByRole("dialog", { name: "イベント詳細" })).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "このイベントを削除" }));
    expect(await screen.findByRole("status")).toHaveTextContent(
      "イベント「通報イベント」を削除しました",
    );
    expect(screen.queryByRole("dialog", { name: "イベント詳細" })).not.toBeInTheDocument();
    expect(screen.queryByText("通報イベント")).not.toBeInTheDocument();
  });

  it("削除が 404(既に削除済み)のときはエラー表示してカレンダーを再取得する", async () => {
    let calendarCalls = 0;
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        if (init?.method === "DELETE" && url.endsWith("/events/100")) {
          return new Response(JSON.stringify({ error: "見つからない" }), { status: 404 });
        }
        calendarCalls += 1;
        return new Response(
          JSON.stringify({
            year: 2026,
            month: 12,
            events: calendarCalls === 1 ? calendarEvents : [calendarEvents[1]],
          }),
        );
      }),
    );

    render(<AdminEventCalendarPage initialYear={2026} initialMonth={12} />);
    expect(await screen.findByText("通報イベント")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /^12月20日/ }));
    fireEvent.click(screen.getAllByRole("button", { name: "削除" })[0]);

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "イベントを削除できませんでした: 見つからない",
    );
    await waitFor(() => expect(calendarCalls).toBe(2));
  });

  it("削除が API エラー(500)のときはエラー表示しカレンダーを残す", async () => {
    let calendarCalls = 0;
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        if (init?.method === "DELETE" && url.endsWith("/events/100")) {
          return new Response(JSON.stringify({ error: "サーバーエラー" }), { status: 500 });
        }
        calendarCalls += 1;
        return new Response(JSON.stringify({ year: 2026, month: 12, events: calendarEvents }));
      }),
    );

    render(<AdminEventCalendarPage initialYear={2026} initialMonth={12} />);
    expect(await screen.findByText("通報イベント")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /^12月20日/ }));
    fireEvent.click(screen.getAllByRole("button", { name: "削除" })[0]);

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "イベントを削除できませんでした: サーバーエラー",
    );
    expect(screen.getAllByText("通報イベント").length).toBeGreaterThanOrEqual(1);
    expect(calendarCalls).toBe(1);
  });

  it("削除確認でキャンセルすると DELETE を送らない", async () => {
    const confirmSpy = vi.spyOn(window, "confirm").mockReturnValue(false);
    const calls: string[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        const method = init?.method ?? "GET";
        calls.push(`${method} ${url}`);
        return new Response(JSON.stringify({ year: 2026, month: 12, events: calendarEvents }));
      }),
    );

    render(<AdminEventCalendarPage initialYear={2026} initialMonth={12} />);
    expect(await screen.findByText("通報イベント")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /^12月20日/ }));
    fireEvent.click(screen.getAllByRole("button", { name: "削除" })[0]);

    expect(confirmSpy).toHaveBeenCalledTimes(1);
    expect(confirmSpy.mock.calls[0][0]).toContain("通報イベント");
    expect(confirmSpy.mock.calls[0][0]).toContain("中止のお知らせ");
    expect(confirmSpy.mock.calls[0][0]).toContain("元に戻せません");
    expect(calls.some((c) => c.startsWith("DELETE "))).toBe(false);
    expect(screen.getAllByText("通報イベント").length).toBeGreaterThanOrEqual(1);
  });

  it("削除中に 401 が返ったら onUnauthorized を呼ぶ", async () => {
    const onUnauthorized = vi.fn();
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        if (init?.method === "DELETE" && url.endsWith("/events/100")) {
          return new Response(JSON.stringify({ error: "認証が必要です" }), { status: 401 });
        }
        return new Response(JSON.stringify({ year: 2026, month: 12, events: calendarEvents }));
      }),
    );

    render(
      <AdminEventCalendarPage
        initialYear={2026}
        initialMonth={12}
        onUnauthorized={onUnauthorized}
      />,
    );
    expect(await screen.findByText("通報イベント")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /^12月20日/ }));
    fireEvent.click(screen.getAllByRole("button", { name: "削除" })[0]);

    await waitFor(() => expect(onUnauthorized).toHaveBeenCalledTimes(1));
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });
});
