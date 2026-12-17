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
import { formatDateTime } from "../routes";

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

  return (
    <section>
      <h2>検索（管理者）</h2>

      <div className="tab-bar" role="tablist" aria-label="検索対象の種類">
        <button
          type="button"
          role="tab"
          aria-selected={kind === "users"}
          className={kind === "users" ? "tab-button active" : "tab-button"}
          onClick={() => {
            setKind("users");
            setSearched(false);
            setError(null);
          }}
        >
          ユーザー
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={kind === "posts"}
          className={kind === "posts" ? "tab-button active" : "tab-button"}
          onClick={() => {
            setKind("posts");
            setSearched(false);
            setError(null);
          }}
        >
          投稿
        </button>
      </div>

      <form className="search-form" onSubmit={(e) => void handleSearch(e)}>
        <input
          type="search"
          aria-label="検索キーワード"
          placeholder={kind === "users" ? "名前・メール・学籍番号・学科" : "本文・場所・投稿者名"}
          value={keyword}
          onChange={(e) => setKeyword(e.target.value)}
        />
        <button type="submit" className="btn-primary" disabled={loading}>
          {loading ? "検索中..." : "検索"}
        </button>
      </form>

      {error && (
        <p role="alert" className="alert-error">
          {error}
        </p>
      )}
      {loadingDetail && <p>詳細を読み込み中...</p>}

      {searched && !loading && kind === "users" && (
        <table className="data-table">
          <thead>
            <tr>
              <th>名前</th>
              <th>アカウント</th>
              <th>所属</th>
              <th>状態</th>
              <th>操作</th>
            </tr>
          </thead>
          <tbody>
            {users.length === 0 ? (
              <tr>
                <td colSpan={5} className="empty-cell">
                  該当するユーザーが見つかりませんでした。
                </td>
              </tr>
            ) : (
              users.map((u) => (
                <tr key={u.user_id}>
                  <td>{u.display_name ?? "（表示名なし）"}</td>
                  <td>
                    <div>{u.email}</div>
                    {u.student_number && <span className="muted">{u.student_number}</span>}
                  </td>
                  <td>
                    {u.user_type === "staff"
                      ? "教職員"
                      : [u.college, u.department_name, u.grade != null ? `${u.grade}年` : null]
                          .filter(Boolean)
                          .join(" ") || "—"}
                  </td>
                  <td>
                    <span
                      className={
                        u.state === "suspended" ? "badge badge-danger" : "badge badge-executed"
                      }
                    >
                      {userStateLabel(u.state)}
                    </span>
                  </td>
                  <td>
                    <button
                      type="button"
                      className="btn-secondary"
                      onClick={() => setSelectedUser(u)}
                    >
                      詳細
                    </button>
                  </td>
                </tr>
              ))
            )}
          </tbody>
        </table>
      )}

      {searched && !loading && kind === "posts" && (
        <table className="data-table">
          <thead>
            <tr>
              <th>ID</th>
              <th>投稿者</th>
              <th>内容</th>
              <th>公開範囲</th>
              <th>投稿日時</th>
              <th>操作</th>
            </tr>
          </thead>
          <tbody>
            {posts.length === 0 ? (
              <tr>
                <td colSpan={6} className="empty-cell">
                  該当する投稿が見つかりませんでした。
                </td>
              </tr>
            ) : (
              posts.map((p) => (
                <tr key={p.post_id}>
                  <td>#{p.post_id}</td>
                  <td>
                    <div>{p.author.display_name}</div>
                    <span className="muted">{p.author_email}</span>
                  </td>
                  <td className="preserve-lines">
                    {p.body}
                    {p.is_edited && <span className="muted">（編集済み）</span>}
                  </td>
                  <td>
                    {p.visibility === "selected_departments"
                      ? `学科限定（${p.visibility_department_names.join("・") || "指定あり"}）`
                      : "学内全体"}
                  </td>
                  <td>{formatDateTime(p.posted_at)}</td>
                  <td>
                    <button
                      type="button"
                      className="btn-secondary"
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
      )}

      {selectedUser && (
        <div className="modal-backdrop" role="dialog" aria-modal="true" aria-label="ユーザー詳細">
          <div className="card modal-card">
            <h3>ユーザー詳細 #{selectedUser.user_id}</h3>
            <dl className="detail-list">
              <dt>表示名</dt>
              <dd>{selectedUser.display_name ?? "（表示名なし）"}</dd>
              <dt>メール</dt>
              <dd>{selectedUser.email}</dd>
              <dt>区分</dt>
              <dd>{selectedUser.user_type === "staff" ? "教職員" : "学生"}</dd>
              <dt>学籍番号</dt>
              <dd>{selectedUser.student_number ?? "—"}</dd>
              <dt>所属</dt>
              <dd>
                {[
                  selectedUser.college,
                  selectedUser.department_name,
                  selectedUser.grade != null ? `${selectedUser.grade}年` : null,
                ]
                  .filter(Boolean)
                  .join(" ") || "—"}
              </dd>
              <dt>自己紹介</dt>
              <dd className="preserve-lines">{selectedUser.bio ?? "—"}</dd>
              <dt>状態</dt>
              <dd>{userStateLabel(selectedUser.state)}</dd>
              {selectedUser.suspend_reason && (
                <>
                  <dt>停止理由</dt>
                  <dd>{selectedUser.suspend_reason}</dd>
                </>
              )}
              <dt>登録日時</dt>
              <dd>{formatDateTime(selectedUser.created_at)}</dd>
            </dl>
            <button type="button" className="btn-secondary" onClick={() => setSelectedUser(null)}>
              閉じる
            </button>
          </div>
        </div>
      )}

      {selectedPostDetail && (
        <div className="modal-backdrop" role="dialog" aria-modal="true" aria-label="投稿詳細">
          <div className="card modal-card">
            <h3>投稿詳細 #{selectedPostDetail.post.post_id}</h3>
            <dl className="detail-list">
              <dt>投稿者</dt>
              <dd>
                {selectedPostDetail.post.author.display_name}（
                {selectedPostDetail.post.author_email}）
              </dd>
              <dt>投稿日時</dt>
              <dd>
                {formatDateTime(selectedPostDetail.post.posted_at)}
                {selectedPostDetail.post.is_edited && "（編集済み）"}
              </dd>
              <dt>本文</dt>
              <dd className="preserve-lines">{selectedPostDetail.post.body}</dd>
              <dt>コメント数</dt>
              <dd>{selectedPostDetail.comments.length} 件</dd>
            </dl>
            {selectedPostDetail.comments.length > 0 && (
              <ul className="simple-list">
                {selectedPostDetail.comments.map((c) => (
                  <li key={c.post_id}>
                    <strong>{c.author.display_name}</strong>: {c.body}
                  </li>
                ))}
              </ul>
            )}
            <button
              type="button"
              className="btn-secondary"
              onClick={() => setSelectedPostDetail(null)}
            >
              閉じる
            </button>
          </div>
        </div>
      )}
    </section>
  );
}
