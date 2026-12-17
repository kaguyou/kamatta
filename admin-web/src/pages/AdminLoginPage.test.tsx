import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { getStoredToken } from "../api/client";
import { AdminLoginPage } from "./AdminLoginPage";

describe("AdminLoginPage (sd24)", () => {
  beforeEach(() => {
    window.sessionStorage.clear();
  });

  it("開発用ログインで dev:<sub>:<email> を送り成功時に sessionStorage へ保存する", async () => {
    const onLoginSuccess = vi.fn();
    const fetchMock = vi.fn(
      async () =>
        new Response(
          JSON.stringify({
            status: "success",
            admin_id: 1,
            token: "secret-admin-token",
            expires_at: "2027-01-16T00:00:00Z",
          }),
        ),
    );
    vi.stubGlobal("fetch", fetchMock);

    render(<AdminLoginPage onLoginSuccess={onLoginSuccess} devAuthEnabled={true} />);

    fireEvent.click(screen.getByRole("button", { name: "開発用ログイン" }));

    await waitFor(() => expect(onLoginSuccess).toHaveBeenCalledTimes(1));
    expect(getStoredToken()).toBe("secret-admin-token");
    expect(fetchMock).toHaveBeenCalledWith(
      "/api/admin/auth/login",
      expect.objectContaining({
        method: "POST",
        body: JSON.stringify({ id_token: "dev:admin1:dev-admin@g.neec.ac.jp" }),
      }),
    );
  });

  it("停止中や未登録の応答時にエラーメッセージを表示する", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => new Response(JSON.stringify({ status: "suspended" }))),
    );

    render(<AdminLoginPage onLoginSuccess={vi.fn()} devAuthEnabled={true} />);
    fireEvent.click(screen.getByRole("button", { name: "開発用ログイン" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("停止中");
    expect(getStoredToken()).toBeNull();
  });

  it("本番モード(devAuthEnabled=false)では開発用ログインフォームを出さない", () => {
    render(
      <AdminLoginPage
        onLoginSuccess={vi.fn()}
        googleClientId="test-client-id"
        devAuthEnabled={false}
      />,
    );
    expect(screen.queryByRole("button", { name: "開発用ログイン" })).not.toBeInTheDocument();
    expect(screen.getByTestId("gis-button-container")).toBeInTheDocument();
  });

  it.each([
    // backend/seed/dev.sql の先頭のコメントと backend/AGENTS.md に書いた dev: トークンと同じであること
    ["管理者 太郎", "dev:admin1:dev-admin@g.neec.ac.jp"],
    ["管理者 花子", "dev:admin2:dev-admin2@g.neec.ac.jp"],
    ["管理者 次郎", "dev:admin3:dev-admin3@g.neec.ac.jp"],
  ])("開発用の「%s」ボタンは seed と同じ %s を送る", async (label, idToken) => {
    const fetchMock = vi.fn(
      async () =>
        new Response(
          JSON.stringify({
            status: "success",
            admin_id: 1,
            token: "t",
            expires_at: "2027-01-16T00:00:00Z",
          }),
        ),
    );
    vi.stubGlobal("fetch", fetchMock);

    render(<AdminLoginPage onLoginSuccess={vi.fn()} devAuthEnabled={true} />);
    fireEvent.click(screen.getByRole("button", { name: label }));
    fireEvent.click(screen.getByRole("button", { name: "開発用ログイン" }));

    await waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(1));
    expect(fetchMock).toHaveBeenCalledWith(
      "/api/admin/auth/login",
      expect.objectContaining({ body: JSON.stringify({ id_token: idToken }) }),
    );
  });
});
