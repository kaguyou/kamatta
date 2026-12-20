import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { getStoredToken } from "../api/client";
import { AdminLoginPage } from "./AdminLoginPage";

describe("AdminLoginPage (sd24)", () => {
  beforeEach(() => {
    window.sessionStorage.clear();
  });

  afterEach(() => {
    delete window.google;
    document
      .querySelectorAll('script[src="https://accounts.google.com/gsi/client"]')
      .forEach((el) => el.remove());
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

  it("Google の公式ボタンを隠さずにそのまま描き、デザインの偽のボタンは出さない", () => {
    const initialize = vi.fn();
    const renderButton = vi.fn();
    window.google = { accounts: { id: { initialize, renderButton } } };

    render(
      <AdminLoginPage
        onLoginSuccess={vi.fn()}
        googleClientId="test-client-id"
        devAuthEnabled={false}
      />,
    );

    expect(initialize).toHaveBeenCalledWith(
      expect.objectContaining({ client_id: "test-client-id" }),
    );
    const container = screen.getByTestId("gis-button-container");
    expect(renderButton).toHaveBeenCalledWith(
      container,
      expect.objectContaining({
        theme: "outline",
        size: "large",
        text: "signin_with",
        width: 376,
        locale: "ja",
      }),
    );
    // 透明に重ねる形をやめた(ADR-0108 の追記): 公式ボタンの入れ物は見える、偽のボタンは無い
    expect(container).not.toHaveClass("gis-overlay");
    expect(screen.queryByRole("button", { name: /Googleでログイン/ })).not.toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("Google ログインのスクリプトを読み込めなかったら、見える形で知らせる", async () => {
    render(
      <AdminLoginPage
        onLoginSuccess={vi.fn()}
        googleClientId="test-client-id"
        devAuthEnabled={false}
      />,
    );

    const script = document.querySelector<HTMLScriptElement>(
      'script[src="https://accounts.google.com/gsi/client"]',
    );
    expect(script).not.toBeNull();
    fireEvent.error(script!);

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Google ログインを読み込めませんでした。通信や拡張機能の設定を確かめて、再読み込みしてください。",
    );
  });

  it("Google ログインのスクリプトが決まった時間内に使えるようにならなければ、見える形で知らせる", async () => {
    render(
      <AdminLoginPage
        onLoginSuccess={vi.fn()}
        googleClientId="test-client-id"
        devAuthEnabled={false}
        gisLoadTimeoutMs={10}
      />,
    );

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Google ログインを読み込めませんでした。",
    );
  });
});
