import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { ReportDetailPage } from "./ReportDetailPage";
import { ReportsPage } from "./ReportsPage";

describe("ReportsPage (sd25)", () => {
  it("既定は図どおり未対応の通報だけを出し、詳細遷移と「すべて」への切り替えが動く", async () => {
    const fetchMock = vi.fn(async (input: RequestInfo | URL) => {
      const url = String(input);
      if (url.includes("status=pending")) {
        return new Response(
          JSON.stringify({
            counts: { pending_reports: 2, suspended_users: 1, pending_permission_requests: 3 },
            reports: [
              {
                report_id: 10,
                target_type: "post",
                target_id: 50,
                target_summary: "問題の投稿",
                target_user_id: 5,
                target_user_display_name: "投稿者A",
                reporter_id: 2,
                reporter_display_name: "通報者B",
                reason: 1,
                reason_label: "嫌がらせ・誹謗中傷",
                detail: "暴言",
                reported_at: "2026-12-17T10:00:00Z",
                status: "pending",
                action_detail: null,
              },
            ],
          }),
        );
      }
      return new Response(
        JSON.stringify({
          counts: { pending_reports: 2, suspended_users: 1, pending_permission_requests: 3 },
          reports: [
            {
              report_id: 10,
              target_type: "post",
              target_id: 50,
              target_summary: "問題の投稿",
              target_user_id: 5,
              target_user_display_name: "投稿者A",
              reporter_id: 2,
              reporter_display_name: "通報者B",
              reason: 1,
              reason_label: "嫌がらせ・誹謗中傷",
              detail: "暴言",
              reported_at: "2026-12-17T10:00:00Z",
              status: "pending",
              action_detail: null,
            },
            {
              report_id: 11,
              target_type: "direct_message",
              target_id: 70,
              target_summary: "迷惑DM",
              target_user_id: 6,
              target_user_display_name: "送信者C",
              reporter_id: 2,
              reporter_display_name: "通報者B",
              reason: 6,
              reason_label: "スパム",
              detail: null,
              reported_at: "2026-12-17T09:00:00Z",
              status: "resolved",
              action_detail: "問題なし",
            },
          ],
        }),
      );
    });
    vi.stubGlobal("fetch", fetchMock);
    const onSelect = vi.fn();

    render(<ReportsPage onSelectReport={onSelect} />);

    expect(await screen.findByText("問題の投稿")).toBeInTheDocument();
    expect(String(fetchMock.mock.calls[0][0])).toContain("/admin/reports?status=pending");
    expect(screen.getByRole("tab", { name: "未対応" })).toHaveAttribute("aria-selected", "true");
    expect(screen.getByText("2 件")).toBeInTheDocument();
    expect(screen.getByText("1 件")).toBeInTheDocument();
    expect(screen.getByText("3 件")).toBeInTheDocument();
    expect(screen.queryByText("迷惑DM")).not.toBeInTheDocument();

    fireEvent.click(screen.getAllByRole("button", { name: "詳細" })[0]);
    expect(onSelect).toHaveBeenCalledWith(10);

    fireEvent.click(screen.getByRole("tab", { name: "すべて（未対応優先）" }));
    expect(await screen.findByText("迷惑DM")).toBeInTheDocument();
    expect(String(fetchMock.mock.calls[1][0])).toContain("/admin/reports?status=all");
  });
});

describe("ReportDetailPage (sd26)", () => {
  beforeEach(() => {
    vi.spyOn(window, "confirm").mockReturnValue(true);
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  const postReportDetail = {
    report_id: 10,
    target_type: "post",
    target_id: 50,
    reason: 1,
    reason_label: "嫌がらせ・誹謗中傷",
    detail: "不適切な表現あり",
    reporter: { user_id: 2, display_name: "通報者B", email: "a024c0002@g.neec.ac.jp" },
    reported_at: "2026-12-17T10:00:00Z",
    status: "pending",
    action_detail: null,
    target_user_id: 5,
    target_user_state: "active",
    target: {
      kind: "post",
      post_id: 50,
      reply_to_id: null,
      author_id: 5,
      author_display_name: "投稿者A",
      body: "問題のある本文",
      place: null,
      visibility: "selected_departments",
      posted_at: "2026-12-17T09:00:00Z",
      updated_at: null,
      is_edited: false,
      is_deleted: false,
      deleted_at: null,
      media: [],
    },
  };

  it("投稿を削除すると sd41(DELETE /posts/50) を呼んだ後 resolve を呼んで対応済みに切り替える", async () => {
    const calls: string[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        const method = init?.method ?? "GET";
        calls.push(`${method} ${url}`);
        if (method === "GET") {
          return new Response(JSON.stringify(postReportDetail));
        }
        if (method === "DELETE" && url.endsWith("/posts/50")) {
          return new Response(JSON.stringify({ post_id: 50, status: "deleted" }));
        }
        if (method === "POST" && url.endsWith("/admin/reports/10/resolve")) {
          return new Response(
            JSON.stringify({ report_id: 10, status: "resolved", action_detail: "投稿を削除" }),
          );
        }
        return new Response("{}", { status: 500 });
      }),
    );

    render(<ReportDetailPage reportId={10} onBack={vi.fn()} />);

    expect(await screen.findByText("問題のある本文")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "投稿を削除" }));

    expect(await screen.findByRole("status")).toHaveTextContent(
      "投稿を削除し、通報を対応済みにしました",
    );
    expect(calls).toEqual([
      "GET /api/admin/reports/10",
      "DELETE /api/posts/50",
      "POST /api/admin/reports/10/resolve",
    ]);
  });

  it("本人が先に消していた投稿は sd41 を呼ばず already_deleted で対応済みにする", async () => {
    const calls: string[] = [];
    const bodies: unknown[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        const method = init?.method ?? "GET";
        calls.push(`${method} ${url}`);
        if (method === "GET") {
          return new Response(
            JSON.stringify({
              ...postReportDetail,
              target: {
                ...postReportDetail.target,
                is_deleted: true,
                deleted_at: "2026-12-17T09:30:00Z",
              },
            }),
          );
        }
        bodies.push(JSON.parse(String(init?.body)));
        return new Response(
          JSON.stringify({ report_id: 10, status: "resolved", action_detail: "投稿は削除済み" }),
        );
      }),
    );

    render(<ReportDetailPage reportId={10} onBack={vi.fn()} />);
    fireEvent.click(
      await screen.findByRole("button", { name: "対応済みにする（投稿は削除済み）" }),
    );

    expect(await screen.findByRole("status")).toHaveTextContent(
      "投稿は削除済みのため、通報を対応済みにしました",
    );
    expect(calls).toEqual(["GET /api/admin/reports/10", "POST /api/admin/reports/10/resolve"]);
    expect(bodies).toEqual([{ action: "already_deleted" }]);
  });

  it("停止理由はコードポイントで 500 文字まで送り、501 文字は画面で止める", async () => {
    const bodies: unknown[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn(async (_input: RequestInfo | URL, init?: RequestInit) => {
        if (init?.method === "POST") {
          bodies.push(JSON.parse(String(init.body)));
          return new Response(
            JSON.stringify({
              report_id: 10,
              status: "resolved",
              action_detail: "アカウント停止",
              suspended_user_id: 5,
            }),
          );
        }
        return new Response(JSON.stringify(postReportDetail));
      }),
    );

    render(<ReportDetailPage reportId={10} onBack={vi.fn()} />);
    expect(await screen.findByText("問題のある本文")).toBeInTheDocument();
    // デザインに合わせ、停止理由は「アカウントを停止」で開くダイアログで書く
    fireEvent.click(screen.getByRole("button", { name: "アカウントを停止" }));
    const textarea = screen.getByLabelText(/停止理由/);

    // 絵文字 501 個(UTF-16 では 1002)は送らない
    fireEvent.change(textarea, { target: { value: "😀".repeat(501) } });
    fireEvent.click(screen.getByRole("button", { name: "停止する" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("500 文字以内");
    expect(bodies).toEqual([]);

    // 絵文字 500 個(UTF-16 では 1000)は送る
    fireEvent.change(textarea, { target: { value: "😀".repeat(500) } });
    fireEvent.click(screen.getByRole("button", { name: "停止する" }));
    expect(await screen.findByRole("status")).toHaveTextContent("アカウントを利用停止にし");
    expect(bodies).toEqual([{ reason: "😀".repeat(500) }]);
  });

  it("アカウント停止は理由必須で、409 のとき詳細を残したままエラー表示して再取得する", async () => {
    let detailCalls = 0;
    vi.stubGlobal(
      "fetch",
      vi.fn(async (_input: RequestInfo | URL, init?: RequestInit) => {
        if (init?.method === "POST") {
          return new Response(JSON.stringify({ error: "このアカウントはすでに利用停止中です" }), {
            status: 409,
          });
        }
        detailCalls += 1;
        return new Response(
          JSON.stringify({
            ...postReportDetail,
            target_user_state: detailCalls === 1 ? "active" : "suspended",
          }),
        );
      }),
    );

    render(<ReportDetailPage reportId={10} onBack={vi.fn()} />);
    expect(await screen.findByText("問題のある本文")).toBeInTheDocument();

    // 理由を空にするとクライアント検証で止める(停止理由はダイアログで書く)
    fireEvent.click(screen.getByRole("button", { name: "アカウントを停止" }));
    const textarea = screen.getByLabelText(/停止理由/);
    fireEvent.change(textarea, { target: { value: "   " } });
    fireEvent.click(screen.getByRole("button", { name: "停止する" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("停止理由を入力してください");

    // 理由を入れて送信し 409 → 詳細は消えずエラーを出して再取得する
    fireEvent.change(textarea, { target: { value: "繰り返しの違反" } });
    fireEvent.click(screen.getByRole("button", { name: "停止する" }));

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "このアカウントはすでに利用停止中です",
    );
    expect(screen.getByText("問題のある本文")).toBeInTheDocument();
    await waitFor(() => expect(detailCalls).toBe(2));
  });

  it("問題なしとして閉じると close API を呼んで一覧へ戻る", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async (_input: RequestInfo | URL, init?: RequestInit) => {
        if (init?.method === "POST") {
          return new Response(
            JSON.stringify({ report_id: 10, status: "resolved", action_detail: "問題なし" }),
          );
        }
        return new Response(JSON.stringify(postReportDetail));
      }),
    );
    const onBack = vi.fn();

    render(<ReportDetailPage reportId={10} onBack={onBack} />);
    expect(await screen.findByText("問題のある本文")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "問題なしとして閉じる" }));
    await waitFor(() => expect(onBack).toHaveBeenCalledTimes(1));
  });

  const eventReportDetail = {
    report_id: 20,
    target_type: "event",
    target_id: 100,
    reason: 3,
    reason_label: "不適切な表現",
    detail: "不適切なイベント説明",
    reporter: { user_id: 2, display_name: "通報者B", email: "a024c0002@g.neec.ac.jp" },
    reported_at: "2026-12-17T10:00:00Z",
    status: "pending",
    action_detail: null,
    target_user_id: 5,
    target_user_state: "active",
    target: {
      kind: "event",
      event_id: 100,
      organizer_id: 5,
      organizer_display_name: "ITサークル",
      event_title: "問題のイベント",
      starts_at: "2026-12-20T05:00:00Z",
      ends_at: "2026-12-20T07:00:00Z",
      venue_type: 1,
      place_display: "3号館 1F 大ホール",
      description: "イベントの説明文",
      event_status: 1,
      cancel_reason: null,
      is_deleted: false,
      deleted_at: null,
    },
  };

  it("イベントを削除すると sd40(DELETE /events/100) を呼んだ後 resolve(event_deleted) を呼んで対応済みに切り替える", async () => {
    const calls: string[] = [];
    const bodies: unknown[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        const method = init?.method ?? "GET";
        calls.push(`${method} ${url}`);
        if (method === "GET") {
          return new Response(JSON.stringify(eventReportDetail));
        }
        if (method === "DELETE" && url.endsWith("/events/100")) {
          return new Response(JSON.stringify({ event_id: 100, status: "deleted" }));
        }
        if (method === "POST" && url.endsWith("/admin/reports/20/resolve")) {
          bodies.push(JSON.parse(String(init?.body)));
          return new Response(
            JSON.stringify({
              report_id: 20,
              status: "resolved",
              action_detail: "イベントを削除",
            }),
          );
        }
        return new Response("{}", { status: 500 });
      }),
    );

    render(<ReportDetailPage reportId={20} onBack={vi.fn()} />);

    expect(await screen.findByText("問題のイベント")).toBeInTheDocument();
    expect(screen.queryByText(/#152/)).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "イベントを削除" }));

    expect(await screen.findByRole("status")).toHaveTextContent(
      "イベントを削除し、通報を対応済みにしました",
    );
    expect(calls).toEqual([
      "GET /api/admin/reports/20",
      "DELETE /api/events/100",
      "POST /api/admin/reports/20/resolve",
    ]);
    expect(bodies).toEqual([{ action: "event_deleted" }]);
  });

  it("主催者が先に消していたイベントは sd40 を呼ばず already_deleted で対応済みにする", async () => {
    const calls: string[] = [];
    const bodies: unknown[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        const method = init?.method ?? "GET";
        calls.push(`${method} ${url}`);
        if (method === "GET") {
          return new Response(
            JSON.stringify({
              ...eventReportDetail,
              target: {
                ...eventReportDetail.target,
                is_deleted: true,
                deleted_at: "2026-12-17T09:30:00Z",
              },
            }),
          );
        }
        bodies.push(JSON.parse(String(init?.body)));
        return new Response(
          JSON.stringify({
            report_id: 20,
            status: "resolved",
            action_detail: "イベントは削除済み",
          }),
        );
      }),
    );

    render(<ReportDetailPage reportId={20} onBack={vi.fn()} />);
    fireEvent.click(
      await screen.findByRole("button", { name: "対応済みにする（イベントは削除済み）" }),
    );

    expect(await screen.findByRole("status")).toHaveTextContent(
      "イベントは削除済みのため、通報を対応済みにしました",
    );
    expect(calls).toEqual(["GET /api/admin/reports/20", "POST /api/admin/reports/20/resolve"]);
    expect(bodies).toEqual([{ action: "already_deleted" }]);
  });

  it("イベント削除の API エラー(500)時は resolve を呼ばずエラー表示する", async () => {
    const calls: string[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        const method = init?.method ?? "GET";
        calls.push(`${method} ${url}`);
        if (method === "GET") {
          return new Response(JSON.stringify(eventReportDetail));
        }
        if (method === "DELETE" && url.endsWith("/events/100")) {
          return new Response(JSON.stringify({ error: "内部エラーが発生しました" }), {
            status: 500,
          });
        }
        return new Response("{}", { status: 500 });
      }),
    );

    render(<ReportDetailPage reportId={20} onBack={vi.fn()} />);
    expect(await screen.findByText("問題のイベント")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "イベントを削除" }));

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "イベントを削除できませんでした: 内部エラーが発生しました",
    );
    expect(calls).toEqual(["GET /api/admin/reports/20", "DELETE /api/events/100"]);
  });

  it("イベント削除の確認でキャンセルすると DELETE も resolve も送らない", async () => {
    const confirmSpy = vi.spyOn(window, "confirm").mockReturnValue(false);
    const calls: string[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        const method = init?.method ?? "GET";
        calls.push(`${method} ${url}`);
        return new Response(JSON.stringify(eventReportDetail));
      }),
    );

    render(<ReportDetailPage reportId={20} onBack={vi.fn()} />);
    expect(await screen.findByText("問題のイベント")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "イベントを削除" }));

    expect(confirmSpy).toHaveBeenCalledTimes(1);
    expect(confirmSpy.mock.calls[0][0]).toContain("問題のイベント");
    expect(confirmSpy.mock.calls[0][0]).toContain("中止のお知らせ");
    expect(confirmSpy.mock.calls[0][0]).toContain("元に戻せません");
    expect(calls).toEqual(["GET /api/admin/reports/20"]);
  });

  it("イベント削除が 404(既に削除済み)のときは resolve を呼ばずエラー表示して詳細を再取得する", async () => {
    const calls: string[] = [];
    let detailCalls = 0;
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        const method = init?.method ?? "GET";
        calls.push(`${method} ${url}`);
        if (method === "GET") {
          detailCalls += 1;
          return new Response(
            JSON.stringify({
              ...eventReportDetail,
              target: {
                ...eventReportDetail.target,
                is_deleted: detailCalls > 1,
                deleted_at: detailCalls > 1 ? "2026-12-17T09:50:00Z" : null,
              },
            }),
          );
        }
        if (method === "DELETE" && url.endsWith("/events/100")) {
          return new Response(JSON.stringify({ error: "見つからない" }), { status: 404 });
        }
        return new Response("{}", { status: 500 });
      }),
    );

    render(<ReportDetailPage reportId={20} onBack={vi.fn()} />);
    expect(await screen.findByText("問題のイベント")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "イベントを削除" }));

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "イベントを削除できませんでした: 見つからない",
    );
    expect(
      await screen.findByRole("button", { name: "対応済みにする（イベントは削除済み）" }),
    ).toBeInTheDocument();
    expect(calls).toEqual([
      "GET /api/admin/reports/20",
      "DELETE /api/events/100",
      "GET /api/admin/reports/20",
    ]);
  });

  it("sd40 成功後に resolve が失敗したとき、再試行で sd40 を再送せず event_deleted で完了できる", async () => {
    const calls: string[] = [];
    const bodies: unknown[] = [];
    let resolveAttempts = 0;
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        const method = init?.method ?? "GET";
        calls.push(`${method} ${url}`);
        if (method === "GET") {
          return new Response(JSON.stringify(eventReportDetail));
        }
        if (method === "DELETE" && url.endsWith("/events/100")) {
          return new Response(JSON.stringify({ event_id: 100, status: "deleted" }));
        }
        if (method === "POST" && url.endsWith("/admin/reports/20/resolve")) {
          resolveAttempts += 1;
          bodies.push(JSON.parse(String(init?.body)));
          if (resolveAttempts === 1) {
            return new Response(JSON.stringify({ error: "一時的なエラー" }), { status: 500 });
          }
          return new Response(
            JSON.stringify({
              report_id: 20,
              status: "resolved",
              action_detail: "イベントを削除",
            }),
          );
        }
        return new Response("{}", { status: 500 });
      }),
    );

    render(<ReportDetailPage reportId={20} onBack={vi.fn()} />);
    expect(await screen.findByText("問題のイベント")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "イベントを削除" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("一時的なエラー");

    fireEvent.click(screen.getByRole("button", { name: "対応済みにする（イベントを削除）" }));
    expect(await screen.findByRole("status")).toHaveTextContent(
      "イベントを削除し、通報を対応済みにしました",
    );
    expect(calls).toEqual([
      "GET /api/admin/reports/20",
      "DELETE /api/events/100",
      "POST /api/admin/reports/20/resolve",
      "POST /api/admin/reports/20/resolve",
    ]);
    expect(bodies).toEqual([{ action: "event_deleted" }, { action: "event_deleted" }]);
  });
});
