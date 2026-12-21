import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { LogsPage } from "./LogsPage";

describe("LogsPage (sd29)", () => {
  it("初期表示でユーザーログを取得し、タブ切り替えで管理者ログを取得する", async () => {
    const fetchMock = vi.fn(async (input: RequestInfo | URL) => {
      const url = String(input);
      if (url.includes("/admin/logs/users")) {
        return new Response(
          JSON.stringify({
            logs: [
              {
                log_id: 1,
                user_id: 10,
                user_display_name: "学生太郎",
                user_email: "a024c0001@g.neec.ac.jp",
                logged_at: "2026-12-17T10:00:00Z",
                operation: 1,
                operation_label: "ログイン",
                operation_detail: null,
                target_type: null,
                target_id: null,
              },
            ],
          }),
        );
      }
      return new Response(
        JSON.stringify({
          logs: [
            {
              log_id: 2,
              admin_id: 1,
              admin_name: "管理者太郎",
              admin_email: "dev-admin@g.neec.ac.jp",
              logged_at: "2026-12-17T11:00:00Z",
              operation: 8,
              operation_label: "アカウントの停止解除",
              target_type: "user",
              target_id: 10,
              operation_detail: null,
            },
          ],
        }),
      );
    });
    vi.stubGlobal("fetch", fetchMock);

    render(<LogsPage />);

    expect(await screen.findByText(/学生太郎/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("tab", { name: "管理者ログ" }));

    expect(await screen.findByText("アカウントの停止解除")).toBeInTheDocument();
    // 対象はデザインの「アカウント user_21」「投稿 #1031」に合わせて種類を日本語で書く
    expect(screen.getByText("アカウント #10")).toBeInTheDocument();
    await waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(2));
  });

  it("ユーザーログの「対象」はデザインどおり「投稿 #1042」、対象の無い操作は「なし」", async () => {
    const base = {
      user_id: 10,
      user_display_name: "学生太郎",
      user_email: "a024c0001@g.neec.ac.jp",
      logged_at: "2026-12-17T10:00:00Z",
    };
    vi.stubGlobal(
      "fetch",
      vi.fn(
        async () =>
          new Response(
            JSON.stringify({
              logs: [
                {
                  ...base,
                  log_id: 3,
                  operation: 9,
                  operation_label: "投稿の作成",
                  operation_detail: "post_id=1042",
                  target_type: "post",
                  target_id: 1042,
                },
                {
                  ...base,
                  log_id: 2,
                  operation: 19,
                  operation_label: "通報の作成",
                  operation_detail: "report_id=1,target_type=event,target_id=212,reason=1",
                  target_type: "event",
                  target_id: 212,
                },
                {
                  ...base,
                  log_id: 1,
                  operation: 16,
                  operation_label: "プロフィールの編集",
                  operation_detail: null,
                  target_type: null,
                  target_id: null,
                },
              ],
            }),
          ),
      ),
    );

    render(<LogsPage />);

    const postCell = await screen.findByText("投稿 #1042");
    // 操作の詳しい内容はデザインに無いので、重ねたときの説明に出す
    expect(postCell).toHaveAttribute("title", "post_id=1042");
    expect(screen.getByText("イベント #212")).toBeInTheDocument();
    expect(screen.getByText("なし")).toBeInTheDocument();
    // title だけだとキーボード・タッチ・読み上げで読めないので、対象の下に薄い字でも出す(レビュー対応)
    expect(within(postCell).getByText("post_id=1042")).toHaveClass("mut");
  });

  it("ユーザーの列は名前(メールアドレス)と 2 行目に ID、名前が無いときはメールアドレスを 1 回だけ出す", async () => {
    const base = {
      logged_at: "2026-12-17T10:00:00Z",
      operation: 1,
      operation_label: "ログイン",
      operation_detail: null,
      target_type: null,
      target_id: null,
    };
    vi.stubGlobal(
      "fetch",
      vi.fn(
        async () =>
          new Response(
            JSON.stringify({
              logs: [
                {
                  ...base,
                  log_id: 2,
                  user_id: 21,
                  user_display_name: "学生太郎",
                  user_email: "a024c0001@g.neec.ac.jp",
                },
                {
                  ...base,
                  log_id: 1,
                  user_id: 22,
                  user_display_name: null,
                  user_email: "a024c0002@g.neec.ac.jp",
                },
              ],
            }),
          ),
      ),
    );

    render(<LogsPage />);

    const named = await screen.findByText("学生太郎（a024c0001@g.neec.ac.jp）");
    expect(within(named).getByText("ID 21")).toHaveClass("mut");
    const unnamed = screen.getByText("a024c0002@g.neec.ac.jp");
    expect(unnamed.tagName).toBe("TD");
    expect(within(unnamed).getByText("ID 22")).toHaveClass("mut");
    expect(screen.getAllByText(/a024c0002@g\.neec\.ac\.jp/)).toHaveLength(1);
  });

  it("管理者ログでも操作の詳しい内容を対象の下に出す", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(
        async () =>
          new Response(
            JSON.stringify({
              logs: [
                {
                  log_id: 5,
                  admin_id: 1,
                  admin_name: "管理者太郎",
                  admin_email: "dev-admin@g.neec.ac.jp",
                  logged_at: "2026-12-17T11:00:00Z",
                  operation: 8,
                  operation_label: "アカウントの停止解除",
                  target_type: "user",
                  target_id: 10,
                  operation_detail: "reason=誤って停止",
                },
              ],
            }),
          ),
      ),
    );

    render(<LogsPage />);
    fireEvent.click(screen.getByRole("tab", { name: "管理者ログ" }));

    const cell = await screen.findByText("アカウント #10");
    expect(cell).toHaveAttribute("title", "reason=誤って停止");
    expect(within(cell).getByText("reason=誤って停止")).toHaveClass("mut");
  });
});
