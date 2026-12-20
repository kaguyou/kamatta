import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { getStoredToken, setStoredToken } from "../api/client";
import { Layout } from "../components/Layout";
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

    // デザイン(P2-Admin-Logout-Confirm)ではログアウトはサイドナビの下端にある
    render(
      <Layout currentRoute="profile" onNavigate={vi.fn()} onLoggedOut={onLoggedOut}>
        <AdminProfilePage onNavigateEdit={vi.fn()} onUnauthorized={vi.fn()} />
      </Layout>,
    );

    expect(await screen.findByText("管理者太郎")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "ログアウト" }));
    const dialog = screen.getByRole("dialog", { name: "ログアウトしますか？" });
    expect(dialog).toBeInTheDocument();

    fireEvent.click(within(dialog).getByRole("button", { name: "ログアウト" }));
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

    // ラベルはデザインどおり「名前」(変更できないことは欄の下に書く)
    const nameInput = (await screen.findByLabelText("名前")) as HTMLInputElement;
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

  it("sd35: JPG/PNG 以外や 5 MB 超を弾き、有効な画像は切り抜き後に URL 発行→PUT→PATCH で保存する", async () => {
    const onSaved = vi.fn();
    const croppedBlob = new Blob(["cropped-png"], { type: "image/png" });
    const cropImage = vi.fn().mockResolvedValue({
      blob: croppedBlob,
      contentType: "image/png" as const,
      sizeBytes: croppedBlob.size,
      previewUrl: "data:image/png;base64,Y3JvcHBlZA==",
    });
    const uploadedProfile = {
      ...sampleProfile,
      image_url: "/dev/media/files/signed-tok",
      image_storage_path: "admin-profiles/1/abc.png",
    };
    const fetchMock = vi
      .fn()
      // 1. GET /api/admin/profile
      .mockResolvedValueOnce(new Response(JSON.stringify(sampleProfile)))
      // 2. POST /api/admin/profile/media/upload-url
      .mockResolvedValueOnce(
        new Response(
          JSON.stringify({
            upload_url: "/dev/media/upload/up-tok",
            storage_path: "admin-profiles/1/abc.png",
            method: "PUT",
            content_type: "image/png",
            expires_in_secs: 300,
          }),
        ),
      )
      // 3. PUT /api/dev/media/upload/up-tok
      .mockResolvedValueOnce(new Response(JSON.stringify({ status: "uploaded" }), { status: 200 }))
      // 4. PATCH /api/admin/profile
      .mockResolvedValueOnce(new Response(JSON.stringify(uploadedProfile)));
    vi.stubGlobal("fetch", fetchMock);

    render(<AdminProfileEditPage onSaved={onSaved} onCancel={vi.fn()} cropImage={cropImage} />);

    const fileInput = (await screen.findByLabelText("画像を選ぶ")) as HTMLInputElement;

    // sd35-10: JPG/PNG 以外はエラーを表示し切り抜きしない
    const webpFile = new File(["webp"], "avatar.webp", { type: "image/webp" });
    fireEvent.change(fileInput, { target: { files: [webpFile] } });
    expect(await screen.findByRole("alert")).toHaveTextContent("JPG または PNG");
    expect(cropImage).not.toHaveBeenCalled();

    // sd35-10: 5 MB 超もエラーを表示し切り抜きしない
    const hugeFile = new File([new Uint8Array(5 * 1024 * 1024 + 1)], "huge.png", {
      type: "image/png",
    });
    fireEvent.change(fileInput, { target: { files: [hugeFile] } });
    expect(await screen.findByRole("alert")).toHaveTextContent("5 MB 以下");
    expect(cropImage).not.toHaveBeenCalled();

    // sd35-9: 有効な PNG を選ぶと切り抜いてプレビュー表示する
    const validPng = new File(["png-bytes"], "avatar.png", { type: "image/png" });
    fireEvent.change(fileInput, { target: { files: [validPng] } });
    await waitFor(() => expect(cropImage).toHaveBeenCalledWith(validPng));
    const previewImg = (await screen.findByAltText(
      "選んだ新しいプロフィール画像",
    )) as HTMLImageElement;
    expect(previewImg.src).toBe("data:image/png;base64,Y3JvcHBlZA==");

    // sd35-14〜26: 保存で一時 URL 発行 → PUT → PATCH
    fireEvent.click(screen.getByRole("button", { name: "保存" }));
    await waitFor(() => expect(onSaved).toHaveBeenCalledWith(uploadedProfile));

    expect(fetchMock).toHaveBeenNthCalledWith(
      2,
      "/api/admin/profile/media/upload-url",
      expect.objectContaining({
        method: "POST",
        body: JSON.stringify({ content_type: "image/png", size_bytes: croppedBlob.size }),
      }),
    );
    expect(fetchMock).toHaveBeenNthCalledWith(
      3,
      "/api/dev/media/upload/up-tok",
      expect.objectContaining({
        method: "PUT",
        headers: { "Content-Type": "image/png" },
        body: croppedBlob,
      }),
    );
    expect(fetchMock).toHaveBeenNthCalledWith(
      4,
      "/api/admin/profile",
      expect.objectContaining({
        method: "PATCH",
        body: JSON.stringify({ image_url: "admin-profiles/1/abc.png" }),
      }),
    );
  });

  it("sd34: 開発用ローカルストレージの相対画像 URL に /api を補って表示する", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn().mockResolvedValueOnce(
        new Response(
          JSON.stringify({
            ...sampleProfile,
            image_url: "/dev/media/files/admin-tok",
            image_storage_path: "admin-profiles/1/avatar.png",
          }),
        ),
      ),
    );

    render(<AdminProfilePage onNavigateEdit={vi.fn()} onUnauthorized={vi.fn()} />);
    const img = (await screen.findByAltText("管理者太郎")) as HTMLImageElement;
    expect(img.getAttribute("src")).toBe("/api/dev/media/files/admin-tok");
  });
});
