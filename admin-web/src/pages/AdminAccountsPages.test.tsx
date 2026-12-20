import { fireEvent, render, screen, within } from "@testing-library/react";
import { AdminAddPage } from "./AdminAddPage";
import { AdminListPage } from "./AdminListPage";

describe("AdminListPage (sd30) & AdminAddPage (sd31)", () => {
  it("sd30: 自分と停止申請中を表示し、申請理由の検証後に停止申請を送る", async () => {
    const fetchMock = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
      const url = String(input);
      if (url.endsWith("/admin/admins") && (!init?.method || init.method === "GET")) {
        return new Response(
          JSON.stringify({
            admins: [
              {
                admin_id: 1,
                admin_name: "管理者太郎",
                admin_email: "dev-admin@g.neec.ac.jp",
                image_url: null,
                admin_status: "active",
                created_at: "2026-12-16T00:00:00Z",
                last_login_at: "2026-12-17T10:00:00Z",
                is_self: true,
                has_pending_suspend_request: false,
              },
              {
                admin_id: 2,
                admin_name: "管理者花子",
                admin_email: "dev-admin2@g.neec.ac.jp",
                image_url: null,
                admin_status: "active",
                created_at: "2026-12-16T00:00:00Z",
                last_login_at: null,
                is_self: false,
                has_pending_suspend_request: false,
              },
            ],
          }),
        );
      }
      return new Response(JSON.stringify({ request_id: 10, request_status: "pending" }), {
        status: 201,
      });
    });
    vi.stubGlobal("fetch", fetchMock);

    render(<AdminListPage onNavigateAdd={vi.fn()} />);

    expect(await screen.findByText("自分")).toBeInTheDocument();
    // 自分には停止申請ボタンを出さず、他の利用中管理者には出す
    const suspendButtons = screen.getAllByRole("button", { name: "停止申請" });
    expect(suspendButtons).toHaveLength(1);

    fireEvent.click(suspendButtons[0]);
    fireEvent.click(screen.getByRole("button", { name: "申請する" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("申請理由を入力");

    // ラベルはデザインどおり「申請理由（必須）」
    fireEvent.change(screen.getByLabelText(/申請理由/), { target: { value: "異動のため" } });
    fireEvent.click(screen.getByRole("button", { name: "申請する" }));

    expect(await screen.findByRole("status")).toHaveTextContent("2 名の承認後にすぐ停止されます");
    expect(screen.getByText("停止申請中")).toBeInTheDocument();
  });

  it("sd30: 詳細ダイアログに管理者の画像(署名付きの閲覧 URL)を出し、無ければ初期画像を出す", async () => {
    const base = {
      admin_email: "a@g.neec.ac.jp",
      admin_status: "active",
      created_at: "2026-12-16T00:00:00Z",
      last_login_at: null,
      has_pending_suspend_request: false,
    };
    vi.stubGlobal(
      "fetch",
      vi.fn(
        async () =>
          new Response(
            JSON.stringify({
              admins: [
                {
                  ...base,
                  admin_id: 1,
                  admin_name: "管理者太郎",
                  image_url: "https://storage.example/admin-profiles/1.png?token=abc",
                  is_self: true,
                },
                { ...base, admin_id: 2, admin_name: "管理者花子", image_url: null, is_self: false },
              ],
            }),
          ),
      ),
    );

    render(<AdminListPage onNavigateAdd={vi.fn()} />);
    await screen.findByText("管理者太郎");

    fireEvent.click(screen.getAllByRole("button", { name: "詳細" })[0]);
    const dialog = screen.getByRole("dialog", { name: "管理者太郎" });
    expect(within(dialog).getByRole("img", { name: "管理者太郎" })).toHaveAttribute(
      "src",
      "https://storage.example/admin-profiles/1.png?token=abc",
    );
    fireEvent.click(within(dialog).getByRole("button", { name: "閉じる" }));

    fireEvent.click(screen.getAllByRole("button", { name: "詳細" })[1]);
    expect(
      within(screen.getByRole("dialog", { name: "管理者花子" })).getByRole("img", {
        name: "初期画像",
      }),
    ).toBeInTheDocument();
  });

  it("sd31: 学外ドメインを弾き、登録済み 409 と成功を処理する", async () => {
    const onSuccess = vi.fn();
    vi.stubGlobal(
      "fetch",
      vi
        .fn()
        .mockResolvedValueOnce(
          new Response(JSON.stringify({ error: "衝突: すでに管理者として登録されている" }), {
            status: 409,
          }),
        )
        .mockResolvedValueOnce(
          new Response(JSON.stringify({ request_id: 11, request_status: "pending" }), {
            status: 201,
          }),
        ),
    );

    render(<AdminAddPage onSuccess={onSuccess} onCancel={vi.fn()} />);

    fireEvent.change(screen.getByLabelText("名前"), { target: { value: "新人管理者" } });
    fireEvent.change(screen.getByLabelText(/メールアドレス/), {
      target: { value: "new@gmail.com" },
    });
    fireEvent.change(screen.getByLabelText(/申請理由/), { target: { value: "増員" } });
    fireEvent.click(screen.getByRole("button", { name: "追加を申請する" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("@g.neec.ac.jp");

    // 409 登録済み
    fireEvent.change(screen.getByLabelText(/メールアドレス/), {
      target: { value: "dev-admin@g.neec.ac.jp" },
    });
    fireEvent.click(screen.getByRole("button", { name: "追加を申請する" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "すでに管理者として登録されています",
    );

    // 正常申請
    fireEvent.change(screen.getByLabelText(/メールアドレス/), {
      target: { value: "new-admin@g.neec.ac.jp" },
    });
    fireEvent.click(screen.getByRole("button", { name: "追加を申請する" }));
    await screen.findByRole("button", { name: "追加を申請する" });
    expect(onSuccess).toHaveBeenCalledWith(expect.stringContaining("2 名の承認後にすぐ追加"));
  });

  it("sd31: 申請が通るとデザイン(P2-Admin-Add-Done)どおり完了の帯を出し、入力欄を空にする", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn().mockResolvedValueOnce(
        new Response(JSON.stringify({ request_id: 12, request_status: "pending" }), {
          status: 201,
        }),
      ),
    );

    render(<AdminAddPage />);

    fireEvent.change(screen.getByLabelText("名前"), { target: { value: "山本 さくら" } });
    fireEvent.change(screen.getByLabelText(/メールアドレス/), {
      target: { value: "yamamoto.s@g.neec.ac.jp" },
    });
    fireEvent.change(screen.getByLabelText(/申請理由/), { target: { value: "学生課の担当" } });
    fireEvent.click(screen.getByRole("button", { name: "追加を申請する" }));

    const banner = await screen.findByRole("status");
    expect(banner).toHaveTextContent("追加を申請しました。承認をお待ちください");
    expect(banner).toHaveTextContent(
      "山本 さくら（yamamoto.s@g.neec.ac.jp）の追加を申請しました。",
    );
    expect(banner).toHaveTextContent("「権限申請閲覧」で確認できます。");
    expect(screen.getByLabelText("名前")).toHaveValue("");
    expect(screen.getByLabelText(/メールアドレス/)).toHaveValue("");
  });

  it("sd31: 名前(100)と申請理由(500)の文字数上限は絵文字をコードポイント単位で数える", async () => {
    const emoji = "😀";
    const onSuccess = vi.fn();
    const fetchMock = vi.fn().mockResolvedValue(
      new Response(JSON.stringify({ request_id: 12, request_status: "pending" }), {
        status: 201,
      }),
    );
    vi.stubGlobal("fetch", fetchMock);

    render(<AdminAddPage onSuccess={onSuccess} onCancel={vi.fn()} />);

    const nameInput = screen.getByLabelText("名前");
    const reasonInput = screen.getByLabelText(/申請理由/);
    // UTF-16 で切れる HTML maxLength 属性を使っていないこと
    expect(nameInput).not.toHaveAttribute("maxlength");
    expect(reasonInput).not.toHaveAttribute("maxlength");

    fireEvent.change(screen.getByLabelText(/メールアドレス/), {
      target: { value: "emoji-admin@g.neec.ac.jp" },
    });

    // 名前 101 絵文字は弾く
    fireEvent.change(nameInput, { target: { value: emoji.repeat(101) } });
    fireEvent.change(reasonInput, { target: { value: "理由" } });
    fireEvent.click(screen.getByRole("button", { name: "追加を申請する" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("100 文字以内");
    expect(fetchMock).not.toHaveBeenCalled();

    // 名前 100 絵文字(UTF-16 では 200 単位) + 申請理由 501 絵文字は理由で弾く
    fireEvent.change(nameInput, { target: { value: emoji.repeat(100) } });
    fireEvent.change(reasonInput, { target: { value: emoji.repeat(501) } });
    fireEvent.click(screen.getByRole("button", { name: "追加を申請する" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("500 文字以内");
    expect(fetchMock).not.toHaveBeenCalled();

    // 名前 100 絵文字 + 申請理由 500 絵文字(UTF-16 では 1000 単位)は送信できる
    fireEvent.change(reasonInput, { target: { value: emoji.repeat(500) } });
    expect(screen.getByText("100 / 100 文字")).toBeInTheDocument();
    expect(screen.getByText("500 / 500 文字")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "追加を申請する" }));
    await screen.findByRole("button", { name: "追加を申請する" });
    expect(fetchMock).toHaveBeenCalledTimes(1);
    expect(onSuccess).toHaveBeenCalledTimes(1);
  });
});
