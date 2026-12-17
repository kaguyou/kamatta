// sd28 タイムライン画面（管理者）
import { useEffect, useState } from "react";
import { fetchAdminTimeline, type AdminPostItem } from "../api/adminBrowsing";
import { ApiClientError } from "../api/client";
import { deletePostByAdmin } from "../api/reports";
import { formatDateTime } from "../routes";

const PAGE_SIZE = 20;

type AdminTimelinePageProps = {
  onUnauthorized?: () => void;
};

export function AdminTimelinePage({ onUnauthorized }: AdminTimelinePageProps) {
  const [offset, setOffset] = useState(0);
  const [posts, setPosts] = useState<AdminPostItem[]>([]);
  const [totalCount, setTotalCount] = useState(0);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [deletingId, setDeletingId] = useState<number | null>(null);
  const [reloadTick, setReloadTick] = useState(0);

  // 取り直しの読み込み中表示は、ページを変えたときに出す(effect の中で setState しない)
  function moveOffset(next: number) {
    if (next === offset) return;
    setOffset(next);
    setLoading(true);
  }

  useEffect(() => {
    let active = true;
    fetchAdminTimeline(PAGE_SIZE, offset).then(
      (data) => {
        if (!active) return;
        setPosts(data.posts);
        setTotalCount(data.total_count);
        setLoadError(null);
        setLoading(false);
      },
      (e: unknown) => {
        if (!active) return;
        if (e instanceof ApiClientError && e.status === 401) {
          onUnauthorized?.();
          return;
        }
        setLoadError(e instanceof Error ? e.message : "投稿一覧の取得に失敗しました。");
        setLoading(false);
      },
    );
    return () => {
      active = false;
    };
  }, [offset, onUnauthorized, reloadTick]);

  // sd28 ref 投稿の削除: sd41(DELETE /posts/{post_id}) を再利用して削除する
  async function handleDelete(post: AdminPostItem) {
    setDeletingId(post.post_id);
    setActionError(null);
    setNotice(null);
    try {
      await deletePostByAdmin(post.post_id);
      setPosts((prev) => prev.filter((p) => p.post_id !== post.post_id));
      setTotalCount((c) => Math.max(c - 1, 0));
      setNotice(`投稿 #${post.post_id} を削除しました。`);
    } catch (e: unknown) {
      if (e instanceof ApiClientError && e.status === 401) {
        onUnauthorized?.();
        return;
      }
      setActionError(e instanceof Error ? e.message : "投稿の削除に失敗しました。");
      if (e instanceof ApiClientError && e.status === 404) {
        setReloadTick((t) => t + 1);
      }
    } finally {
      setDeletingId(null);
    }
  }

  const hasPrev = offset > 0;
  const hasNext = offset + PAGE_SIZE < totalCount;

  return (
    <section>
      <div className="section-header">
        <h2>タイムライン（管理者）</h2>
        <span className="muted">全 {totalCount} 件</span>
      </div>

      {notice && (
        <p role="status" className="alert-info">
          {notice}
        </p>
      )}
      {loadError && (
        <p role="alert" className="alert-error">
          {loadError}
        </p>
      )}
      {actionError && (
        <p role="alert" className="alert-error">
          {actionError}
        </p>
      )}
      {loading && <p>読み込み中...</p>}

      {!loading && !loadError && (
        <>
          <table className="data-table">
            <thead>
              <tr>
                <th>投稿番号</th>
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
                    投稿はありません。
                  </td>
                </tr>
              ) : (
                posts.map((post) => (
                  <tr key={post.post_id}>
                    <td>
                      #{post.post_id}
                      {post.reply_to_id != null && (
                        <div className="muted">返信先 #{post.reply_to_id}</div>
                      )}
                    </td>
                    <td>
                      <div>{post.author.display_name}</div>
                      <span className="muted">{post.author_email}</span>
                    </td>
                    <td className="preserve-lines">
                      {post.body}
                      {post.is_edited && <span className="muted">（編集済み）</span>}
                      {post.media.length > 0 && (
                        <div className="muted">添付 {post.media.length} 件</div>
                      )}
                    </td>
                    <td>
                      {post.visibility === "selected_departments"
                        ? `学科限定（${post.visibility_department_names.join("・") || "指定あり"}）`
                        : "学内全体"}
                    </td>
                    <td>{formatDateTime(post.posted_at)}</td>
                    <td>
                      <button
                        type="button"
                        className="btn-danger"
                        disabled={deletingId === post.post_id}
                        onClick={() => void handleDelete(post)}
                      >
                        {deletingId === post.post_id ? "削除中..." : "削除"}
                      </button>
                    </td>
                  </tr>
                ))
              )}
            </tbody>
          </table>

          <div className="pagination-bar">
            <button
              type="button"
              className="btn-secondary"
              disabled={!hasPrev}
              onClick={() => moveOffset(Math.max(offset - PAGE_SIZE, 0))}
            >
              前のページ
            </button>
            <span className="muted">
              {totalCount === 0
                ? "0 件"
                : `${offset + 1}〜${Math.min(offset + posts.length, totalCount)} 件 / ${totalCount} 件`}
            </span>
            <button
              type="button"
              className="btn-secondary"
              disabled={!hasNext}
              onClick={() => moveOffset(offset + PAGE_SIZE)}
            >
              次のページ
            </button>
          </div>
        </>
      )}
    </section>
  );
}
