import { fireEvent, render, screen } from "@testing-library/react";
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
