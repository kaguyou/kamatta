import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { AdminSearchPage } from "./AdminSearchPage";
import { AdminTimelinePage } from "./AdminTimelinePage";

describe("AdminSearchPage (sd27)", () => {
  it("ユーザー検索と投稿検索を切り替えて実行でき、詳細モーダルも開ける", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL) => {
        const url = String(input);
        if (url.includes("/admin/search/users")) {
          return new Response(
            JSON.stringify({
              users: [
                {
                  user_id: 5,
                  display_name: "山田太郎",
                  email: "a024c0005@g.neec.ac.jp",
                  user_type: "student",
                  student_number: "a024c0005",
                  generation: 1,
                  college: "ITカレッジ",
                  department_name: "情報処理科",
                  grade: 2,
                  bio: "よろしくお願いします",
                  state: "active",
                  suspend_reason: null,
                  suspended_at: null,
                  created_at: "2026-12-01T00:00:00Z",
                },
              ],
            }),
          );
        }
        if (url.includes("/admin/search/posts")) {
          return new Response(
            JSON.stringify({
              posts: [
                {
                  post_id: 50,
                  reply_to_id: null,
                  author: {
                    user_id: 5,
                    display_name: "山田太郎",
                    user_type: "student",
                    college: "ITカレッジ",
                    department_name: "情報処理科",
                    grade: 2,
                    icon_url: null,
                  },
                  author_email: "a024c0005@g.neec.ac.jp",
                  author_state: "active",
                  body: "学科限定のお知らせ",
                  place: null,
                  visibility: "selected_departments",
                  visibility_department_names: ["情報処理科"],
                  posted_at: "2026-12-17T10:00:00Z",
                  updated_at: null,
                  is_edited: false,
                  is_pinned: false,
                  like_count: 0,
                  share_count: 0,
                  comment_count: 1,
                  media: [],
                  poll: null,
                },
              ],
            }),
          );
        }
        if (url.endsWith("/admin/posts/50")) {
          return new Response(
            JSON.stringify({
              post: {
                post_id: 50,
                reply_to_id: null,
                author: {
                  user_id: 5,
                  display_name: "山田太郎",
                  user_type: "student",
                  college: "ITカレッジ",
                  department_name: "情報処理科",
                  grade: 2,
                  icon_url: null,
                },
                author_email: "a024c0005@g.neec.ac.jp",
                author_state: "active",
                body: "学科限定のお知らせ",
                place: null,
                visibility: "selected_departments",
                visibility_department_names: ["情報処理科"],
                posted_at: "2026-12-17T10:00:00Z",
                updated_at: null,
                is_edited: false,
                is_pinned: false,
                like_count: 0,
                share_count: 0,
                comment_count: 1,
                media: [],
                poll: null,
              },
              comments: [],
            }),
          );
        }
        return new Response("{}", { status: 404 });
      }),
    );

    render(<AdminSearchPage />);

    const input = screen.getByLabelText("検索キーワード");
    fireEvent.change(input, { target: { value: "山田" } });
    fireEvent.click(screen.getByRole("button", { name: "検索" }));

    expect(await screen.findByText("山田太郎")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "詳細" }));
    expect(screen.getByRole("dialog", { name: "ユーザー詳細" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "閉じる" }));

    // デザインでは検索対象の切り替えは押した状態を持つボタン(aria-pressed)
    fireEvent.click(screen.getByRole("button", { name: "投稿" }));
    fireEvent.change(input, { target: { value: "お知らせ" } });
    fireEvent.click(screen.getByRole("button", { name: "検索" }));

    expect(await screen.findByText("学科限定のお知らせ")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "詳細" }));
    expect(await screen.findByRole("dialog", { name: "投稿詳細" })).toBeInTheDocument();
  });
});

describe("AdminTimelinePage (sd28)", () => {
  it("全投稿を表示し、sd41 で削除でき、削除 404 時も表を残して再取得する", async () => {
    let calls = 0;
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        if (init?.method === "DELETE" && url.endsWith("/posts/50")) {
          return new Response(JSON.stringify({ post_id: 50, status: "deleted" }));
        }
        if (init?.method === "DELETE" && url.endsWith("/posts/51")) {
          return new Response(JSON.stringify({ error: "見つからない" }), { status: 404 });
        }
        calls += 1;
        const posts =
          calls === 1
            ? [
                {
                  post_id: 50,
                  reply_to_id: null,
                  author: {
                    user_id: 5,
                    display_name: "山田太郎",
                    user_type: "student",
                    college: null,
                    department_name: null,
                    grade: null,
                    icon_url: null,
                  },
                  author_email: "a024c0005@g.neec.ac.jp",
                  author_state: "active",
                  body: "1件目の投稿",
                  place: null,
                  visibility: "whole_campus",
                  visibility_department_names: [],
                  posted_at: "2026-12-17T10:00:00Z",
                  updated_at: null,
                  is_edited: false,
                  is_pinned: false,
                  like_count: 0,
                  share_count: 0,
                  comment_count: 0,
                  media: [],
                  poll: null,
                },
                {
                  post_id: 51,
                  reply_to_id: null,
                  author: {
                    user_id: 6,
                    display_name: "鈴木花子",
                    user_type: "student",
                    college: null,
                    department_name: null,
                    grade: null,
                    icon_url: null,
                  },
                  author_email: "a024c0006@g.neec.ac.jp",
                  author_state: "active",
                  body: "2件目の投稿",
                  place: null,
                  visibility: "selected_departments",
                  visibility_department_names: ["情報処理科"],
                  posted_at: "2026-12-17T09:00:00Z",
                  updated_at: null,
                  is_edited: false,
                  is_pinned: false,
                  like_count: 0,
                  share_count: 0,
                  comment_count: 0,
                  media: [],
                  poll: null,
                },
              ]
            : [];
        return new Response(
          JSON.stringify({ posts, total_count: posts.length, limit: 20, offset: 0 }),
        );
      }),
    );

    render(<AdminTimelinePage />);

    expect(await screen.findByText("1件目の投稿")).toBeInTheDocument();
    expect(screen.getByText("2件目の投稿")).toBeInTheDocument();

    fireEvent.click(screen.getAllByRole("button", { name: "削除" })[0]);
    expect(await screen.findByRole("status")).toHaveTextContent("投稿 #50 を削除しました");
    expect(screen.queryByText("1件目の投稿")).not.toBeInTheDocument();

    // 2件目で 404 → エラーを出し、再取得する
    fireEvent.click(screen.getByRole("button", { name: "削除" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("見つからない");
    await waitFor(() => expect(calls).toBe(2));
  });
});
