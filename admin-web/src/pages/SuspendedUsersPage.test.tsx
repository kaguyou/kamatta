import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { SuspendedUsersPage } from "./SuspendedUsersPage";

describe("SuspendedUsersPage (sd32)", () => {
  it("停止済みアカウント一覧を表示し、停止解除で一覧から消す", async () => {
    vi.stubGlobal(
      "fetch",
      vi
        .fn()
        .mockResolvedValueOnce(
          new Response(
            JSON.stringify({
              accounts: [
                {
                  user_id: 20,
                  display_name: "停止学生",
                  email: "a024c9999@g.neec.ac.jp",
                  user_type: 1,
                  student_number: "a024c9999",
                  generation: 1,
                  suspend_reason: "スパム",
                  suspended_at: "2026-12-17T09:00:00Z",
                },
              ],
            }),
          ),
        )
        .mockResolvedValueOnce(new Response(JSON.stringify({ user_id: 20, status: "active" }))),
    );

    render(<SuspendedUsersPage />);

    expect(await screen.findByText("停止学生")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "停止解除" }));

    expect(await screen.findByRole("status")).toHaveTextContent("利用停止を解除");
    expect(screen.getByText("停止済みのアカウントはありません。")).toBeInTheDocument();
  });
});

describe("SuspendedUsersPage (sd32) 停止解除の失敗", () => {
  it("停止解除が 409 になっても表は残し、上に理由を出して一覧を取り直す", async () => {
    const account = (userId: number, name: string) => ({
      user_id: userId,
      display_name: name,
      email: `a024c${userId}@g.neec.ac.jp`,
      user_type: 1,
      student_number: `a024c${userId}`,
      generation: 1,
      suspend_reason: "スパム",
      suspended_at: "2026-12-17T09:00:00Z",
    });
    let listCalls = 0;
    const fetchMock = vi.fn(async (_input: RequestInfo | URL, init?: RequestInit) => {
      if (init?.method === "POST") {
        return new Response(JSON.stringify({ error: "このアカウントは停止中ではありません" }), {
          status: 409,
        });
      }
      listCalls += 1;
      // 2 回目の取得では、ほかの管理者が先に解除して 1 人だけ残っている
      const accounts =
        listCalls === 1
          ? [account(20, "停止学生"), account(21, "別の停止学生")]
          : [account(21, "別の停止学生")];
      return new Response(JSON.stringify({ accounts }));
    });
    vi.stubGlobal("fetch", fetchMock);

    render(<SuspendedUsersPage />);

    expect(await screen.findByText("停止学生")).toBeInTheDocument();
    fireEvent.click(screen.getAllByRole("button", { name: "停止解除" })[0]);

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "このアカウントは停止中ではありません",
    );
    // 取り直した一覧が表に出る(表は消えない)
    await waitFor(() => expect(screen.queryByText("停止学生")).not.toBeInTheDocument());
    expect(screen.getByRole("table")).toBeInTheDocument();
    expect(screen.getByText("別の停止学生")).toBeInTheDocument();
    expect(screen.getByRole("alert")).toHaveTextContent("このアカウントは停止中ではありません");
    expect(listCalls).toBe(2);
  });
});
