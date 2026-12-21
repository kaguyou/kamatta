import { fireEvent, render, screen } from "@testing-library/react";
import { Layout } from "./Layout";

describe("Layout(サイドナビ・P2-Admin-Logout-Confirm)", () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("デザインの順にナビを並べ、今の画面に印を付け、押すとその画面へ移る", () => {
    const onNavigate = vi.fn();
    render(
      <Layout currentRoute="facilities" onNavigate={onNavigate} onLoggedOut={vi.fn()}>
        <p>中身</p>
      </Layout>,
    );

    const names = screen
      .getAllByRole("button")
      .map((b) => b.textContent)
      .filter((t) => t !== "ログアウト");
    expect(names).toEqual([
      "検索",
      "タイムライン",
      "イベント",
      "学内マップ（施設状況）",
      "イベントカレンダー",
      "ログ閲覧",
      "通報対象閲覧",
      "管理者一覧",
      "管理者アカウント追加",
      "停止済みアカウント",
      "権限申請閲覧",
      "管理者プロフィール",
    ]);
    expect(screen.getByRole("button", { name: "学内マップ（施設状況）" })).toHaveAttribute(
      "aria-current",
      "page",
    );

    fireEvent.click(screen.getByRole("button", { name: "イベントカレンダー" }));
    expect(onNavigate).toHaveBeenCalledWith("event-calendar");
  });

  it("ログアウトの確認でキャンセルを押すと、何も送らずにダイアログを閉じる", () => {
    const fetchMock = vi.fn();
    vi.stubGlobal("fetch", fetchMock);
    const onLoggedOut = vi.fn();
    render(
      <Layout currentRoute="profile" onNavigate={vi.fn()} onLoggedOut={onLoggedOut}>
        <p>中身</p>
      </Layout>,
    );

    fireEvent.click(screen.getByRole("button", { name: "ログアウト" }));
    expect(screen.getByRole("dialog", { name: "ログアウトしますか？" })).toHaveTextContent(
      "管理画面を使うには、もう一度ログインが必要になります。",
    );
    fireEvent.click(screen.getByRole("button", { name: "キャンセル" }));

    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(fetchMock).not.toHaveBeenCalled();
    expect(onLoggedOut).not.toHaveBeenCalled();
  });
});
