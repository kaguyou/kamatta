// sd27 検索画面（管理者）
import { useState, type FormEvent } from "react";
import {
  fetchAdminPostDetail,
  searchAdminPosts,
  searchAdminUsers,
  type AdminPostDetailOutcome,
  type AdminPostItem,
  type AdminSearchUserItem,
} from "../api/adminBrowsing";
import { ApiClientError } from "../api/client";
import { userStateLabel } from "../api/reports";
import { ErrorBanner } from "../components/Banner";
import { Dialog } from "../components/Dialog";
import { KeyValue } from "../components/KeyValue";
import { formatAgo, formatDateTime } from "../utils/dateFormat";

type SearchKind = "users" | "posts";

type AdminSearchPageProps = {
  onUnauthorized?: () => void;
};

export function AdminSearchPage({ onUnauthorized }: AdminSearchPageProps) {
  const [kind, setKind] = useState<SearchKind>("users");
  const [keyword, setKeyword] = useState("");
  const [searched, setSearched] = useState(false);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [users, setUsers] = useState<AdminSearchUserItem[]>([]);
  const [posts, setPosts] = useState<AdminPostItem[]>([]);
  const [selectedUser, setSelectedUser] = useState<AdminSearchUserItem | null>(null);
  const [selectedPostDetail, setSelectedPostDetail] = useState<AdminPostDetailOutcome | null>(null);
  const [loadingDetail, setLoadingDetail] = useState(false);

  async function handleSearch(e: FormEvent) {
    e.preventDefault();
    const trimmed = keyword.trim();
    if (trimmed.length === 0) {
      setError("検索キーワードを入力してください。");
      return;
    }
    setLoading(true);
    setError(null);
    setSelectedUser(null);
    setSelectedPostDetail(null);
    try {
      if (kind === "users") {
        const res = await searchAdminUsers(trimmed);
        setUsers(res);
        setPosts([]);
      } else {
        const res = await searchAdminPosts(trimmed);
        setPosts(res);
        setUsers([]);
      }
      setSearched(true);
    } catch (err: unknown) {
      if (err instanceof ApiClientError && err.status === 401) {
        onUnauthorized?.();
        return;
      }
      setError(err instanceof Error ? err.message : "検索に失敗しました。");
    } finally {
      setLoading(false);
    }
  }

  async function handleOpenPostDetail(postId: number) {
    setLoadingDetail(true);
    setError(null);
    try {
      const detail = await fetchAdminPostDetail(postId);
      setSelectedPostDetail(detail);
    } catch (err: unknown) {
      if (err instanceof ApiClientError && err.status === 401) {
        onUnauthorized?.();
        return;
      }
      setError(err instanceof Error ? err.message : "投稿詳細の取得に失敗しました。");
    } finally {
      setLoadingDetail(false);
    }
  }

  function selectKind(next: SearchKind) {
    setKind(next);
    setSearched(false);
    setError(null);
  }

  return (
    <>
      <h1>検索</h1>
      <form className="row" onSubmit={(e) => void handleSearch(e)}>
        <input
          className="in"
          aria-label="検索キーワード"
          value={keyword}
          onChange={(e) => setKeyword(e.target.value)}
          style={{ flex: 1, minWidth: 0 }}
        />
        <button type="submit" className="btn" disabled={loading}>
          {loading ? "検索中..." : "検索"}
        </button>
      </form>
      <div className="row" role="group" aria-label="検索対象">
        <button
          type="button"
          className={kind === "users" ? "btn m" : "btn s m"}
          aria-pressed={kind === "users"}
          onClick={() => selectKind("users")}
        >
          ユーザー
        </button>
        <button
          type="button"
          className={kind === "posts" ? "btn m" : "btn s m"}
          aria-pressed={kind === "posts"}
          onClick={() => selectKind("posts")}
        >
          投稿
        </button>
      </div>

      {error && <ErrorBanner>{error}</ErrorBanner>}
      {loadingDetail && <p className="loading">詳細を読み込み中...</p>}

      {searched && !loading && kind === "users" && (
        <div className="card">
          <table>
            <thead>
              <tr>
                <th>名前</th>
                <th>アカウント</th>
                <th>カレッジ・学科・学年</th>
                <th>状態</th>
                <th></th>
              </tr>
            </thead>
            <tbody>
              {users.length === 0 ? (
                <tr>
                  <td colSpan={5} className="empty">
                    該当するユーザーが見つかりませんでした。
                  </td>
                </tr>
              ) : (
                users.map((u) => (
                  <tr key={u.user_id}>
                    <td>{u.display_name ?? "（表示名なし）"}</td>
                    <td>{u.email}</td>
                    <td>{affiliation(u)}</td>
                    <td>
                      <span className={u.state === "suspended" ? "pill r" : "pill"}>
                        {u.state === "suspended" ? "停止中" : userStateLabel(u.state)}
                      </span>
                    </td>
                    <td>
                      <button type="button" className="btn s m" onClick={() => setSelectedUser(u)}>
                        詳細
                      </button>
                    </td>
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>
      )}

      {searched && !loading && kind === "posts" && (
        <div className="card">
          <table>
            <thead>
              <tr>
                <th>投稿</th>
                <th>投稿者</th>
                <th>内容</th>
                <th>投稿日時</th>
                <th></th>
              </tr>
            </thead>
            <tbody>
              {posts.length === 0 ? (
                <tr>
                  <td colSpan={5} className="empty">
                    該当する投稿が見つかりませんでした。
                  </td>
                </tr>
              ) : (
                posts.map((p) => (
                  <tr key={p.post_id}>
                    <td className="nw">#{p.post_id}</td>
                    <td>{p.author.display_name}</td>
                    <td className="pre">{p.body}</td>
                    <td className="nw">{formatAgo(p.posted_at)}</td>
                    <td>
                      <button
                        type="button"
                        className="btn s m"
                        onClick={() => void handleOpenPostDetail(p.post_id)}
                      >
                        詳細
                      </button>
                    </td>
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>
      )}

      {selectedUser && (
        <Dialog title="ユーザー詳細" size="lg" onClose={() => setSelectedUser(null)}>
          <div className="kv" style={{ marginTop: 8 }}>
            <KeyValue label="表示名" width={96}>
              {selectedUser.display_name ?? "（表示名なし）"}
            </KeyValue>
            <KeyValue label="アカウント" width={96}>
              {selectedUser.email}
            </KeyValue>
            <KeyValue label="区分" width={96}>
              {selectedUser.user_type === "staff" ? "教職員" : "学生"}
            </KeyValue>
            <KeyValue label="学籍番号" width={96}>
              {selectedUser.student_number ?? "—"}
            </KeyValue>
            <KeyValue label="所属" width={96}>
              {affiliation(selectedUser)}
            </KeyValue>
            <KeyValue label="自己紹介" width={96}>
              <span className="pre">{selectedUser.bio ?? "—"}</span>
            </KeyValue>
            <KeyValue label="状態" width={96}>
              {userStateLabel(selectedUser.state)}
            </KeyValue>
            {selectedUser.suspend_reason && (
              <KeyValue label="停止理由" width={96}>
                {selectedUser.suspend_reason}
              </KeyValue>
            )}
            <KeyValue label="登録日時" width={96}>
              {formatDateTime(selectedUser.created_at)}
            </KeyValue>
            <KeyValue label="ユーザーID" width={96}>
              #{selectedUser.user_id}
            </KeyValue>
          </div>
          <div className="row acts">
            <button type="button" className="btn s" onClick={() => setSelectedUser(null)}>
              閉じる
            </button>
          </div>
        </Dialog>
      )}

      {selectedPostDetail && (
        <Dialog title="投稿詳細" size="lg" onClose={() => setSelectedPostDetail(null)}>
          <div className="row" style={{ marginTop: 8 }}>
            <div className="av" />
            <div>
              <div className="b">{selectedPostDetail.post.author.display_name}</div>
              <div className="mut">
                投稿 #{selectedPostDetail.post.post_id}・
                {formatDateTime(selectedPostDetail.post.posted_at)}
                {selectedPostDetail.post.is_edited && "（編集済み）"}・
                {selectedPostDetail.post.author_email}
              </div>
            </div>
          </div>
          <div className="t pre">{selectedPostDetail.post.body}</div>
          <div className="b" style={{ marginTop: 8 }}>
            コメント {selectedPostDetail.comments.length}件
          </div>
          {selectedPostDetail.comments.map((c) => (
            <div key={c.post_id} className="t">
              <b>{c.author.display_name}</b>：{c.body}
            </div>
          ))}
          <div className="row acts">
            <button type="button" className="btn s" onClick={() => setSelectedPostDetail(null)}>
              閉じる
            </button>
          </div>
        </Dialog>
      )}
    </>
  );
}

/** 「ITカレッジ・ITスペシャリスト科 2年」(デザインの「カレッジ・学科・学年」) */
function affiliation(u: {
  user_type: "student" | "staff";
  college: string | null;
  department_name: string | null;
  grade: number | null;
}): string {
  if (u.user_type === "staff") return "教職員";
  const head = [u.college, u.department_name].filter(Boolean).join("・");
  const grade = u.grade != null ? `${u.grade}年` : "";
  return [head, grade].filter(Boolean).join(" ") || "—";
}
