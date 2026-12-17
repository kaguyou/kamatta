import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { getStoredToken, setStoredToken } from "../api/client";
import { AdminProfileEditPage } from "./AdminProfileEditPage";
import { AdminProfilePage } from "./AdminProfilePage";

describe("AdminProfilePage (sd34) & AdminProfileEditPage (sd35)", () => {
  const sampleProfile = {
    admin_id: 1,
    admin_name: "管理者太郎",
    admin_email: "dev-admin@g.neec.ac.jp",
    image_url: "https://example.com/old.png",
    admin_status: "active" as const,
    created_at: "2026-12-16T00:00:00Z",
    last_login_at: "2026-12-17T10:00:00Z",
  };

  it("sd34: プロフィールを表示し、確認ダイアログ経由でログアウトしてトークンを消す", async () => {
    setStoredToken("admin-tok");
    const onLoggedOut = vi.fn();
    vi.stubGlobal(
      "fetch",
      vi
        .fn()
        .mockResolvedValueOnce(new Response(JSON.stringify(sampleProfile)))
        .mockResolvedValueOnce(new Response(JSON.stringify({ status: "logged_out" }))),
    );

    render(<AdminProfilePage onNavigateEdit={vi.fn()} onLoggedOut={onLoggedOut} />);

    expect(await screen.findByText("管理者太郎")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "ログアウト" }));
    expect(screen.getByRole("dialog", { name: "ログアウトの確認" })).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "ログアウトする" }));
    await waitFor(() => expect(onLoggedOut).toHaveBeenCalledTimes(1));
    expect(getStoredToken()).toBeNull();
  });

  it("sd35: 名前・メールは変更不可で表示し、画像 URL の削除と保存ができる", async () => {
    const onSaved = vi.fn();
    const updatedProfile = { ...sampleProfile, image_url: null };
    const fetchMock = vi
      .fn()
      .mockResolvedValueOnce(new Response(JSON.stringify(sampleProfile)))
      .mockResolvedValueOnce(new Response(JSON.stringify(updatedProfile)));
    vi.stubGlobal("fetch", fetchMock);

    render(<AdminProfileEditPage onSaved={onSaved} onCancel={vi.fn()} />);

    const nameInput = (await screen.findByLabelText("名前(変更不可)")) as HTMLInputElement;
    expect(nameInput).toBeDisabled();
    expect(nameInput.value).toBe("管理者太郎");

    fireEvent.click(screen.getByRole("button", { name: "画像を削除" }));
    fireEvent.click(screen.getByRole("button", { name: "保存" }));

    await waitFor(() => expect(onSaved).toHaveBeenCalledWith(updatedProfile));
    expect(fetchMock).toHaveBeenLastCalledWith(
      "/api/admin/profile",
      expect.objectContaining({
        method: "PATCH",
        body: JSON.stringify({ image_url: null }),
      }),
    );
  });
});
