import { fireEvent, render, screen } from "@testing-library/react";
import { PermissionRequestsPage } from "./PermissionRequestsPage";

describe("PermissionRequestsPage (sd33)", () => {
  it("他の管理者の申請を承認すると承認数とステータスが更新され、ステータスで絞り込める", async () => {
    const fetchMock = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
      const url = String(input);
      if (url.includes("/approve") && init?.method === "POST") {
        return new Response(
          JSON.stringify({
            request_id: 1,
            approval_count: 2,
            request_status: "executed",
            executed: true,
          }),
        );
      }
      if (url.includes("scope=mine")) {
        return new Response(JSON.stringify({ requests: [] }));
      }
      return new Response(
        JSON.stringify({
          requests: [
            {
              request_id: 1,
              requester_id: 1,
              requester_name: "管理者太郎",
              requested_operation: "add_admin",
              target_admin_id: null,
              target_admin_name: "新人",
              target_admin_email: "new@g.neec.ac.jp",
              target_detail: "新人 (new@g.neec.ac.jp)",
              request_reason: "増員",
              requested_at: "2026-12-17T10:00:00Z",
              request_status: "pending",
              approval_count: 1,
              approved_by_me: false,
            },
          ],
        }),
      );
    });
    vi.stubGlobal("fetch", fetchMock);

    render(<PermissionRequestsPage />);

    expect(await screen.findByText("新人 (new@g.neec.ac.jp)")).toBeInTheDocument();
    expect(screen.getByText("1 / 2")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "承認する" }));

    expect(await screen.findByRole("status")).toHaveTextContent("操作を実行しました");
    expect(screen.getByText("2 / 2")).toBeInTheDocument();
    expect(screen.getByText("実行済み")).toBeInTheDocument();
    expect(screen.getByText("承認済み")).toBeInTheDocument();

    // 承認待ちのみで絞り込むと 0 件になる
    fireEvent.click(screen.getByRole("button", { name: "承認待ちのみ" }));
    expect(screen.getByText("対象の申請はありません。")).toBeInTheDocument();

    // 自分の申請タブ切り替え
    fireEvent.click(screen.getByRole("tab", { name: "自分の申請" }));
    expect(await screen.findByText("対象の申請はありません。")).toBeInTheDocument();
  });
});
