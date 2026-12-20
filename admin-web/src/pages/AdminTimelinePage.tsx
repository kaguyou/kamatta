// sd28 タイムライン画面（管理者）
import { useEffect, useState } from "react";
import { fetchAdminTimeline, type AdminPostItem } from "../api/adminBrowsing";
import { ApiClientError } from "../api/client";
import { deletePostByAdmin } from "../api/reports";
import { DoneBanner, ErrorBanner } from "../components/Banner";
import { formatAgo } from "../utils/dateFormat";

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
    <>
      <h1>タイムライン</h1>

      {notice && <DoneBanner>{notice}</DoneBanner>}
      {loadError && <ErrorBanner>{loadError}</ErrorBanner>}
      {actionError && <ErrorBanner>{actionError}</ErrorBanner>}
      {loading && <p className="loading">読み込み中...</p>}

      {!loading && !loadError && (
        <>
          <div className="card">
            <table>
              <thead>
                <tr>
                  <th>投稿</th>
                  <th>投稿者</th>
                  <th className="grow">内容</th>
                  <th>投稿日時</th>
                  <th></th>
                </tr>
              </thead>
              <tbody>
                {posts.length === 0 ? (
                  <tr>
                    <td colSpan={5} className="empty">
                      投稿はありません。
                    </td>
                  </tr>
                ) : (
                  posts.map((post) => (
                    <tr key={post.post_id}>
                      <td className="nw">
                        #{post.post_id}
                        {post.reply_to_id != null && (
                          <div className="mut">#{post.reply_to_id} へのコメント</div>
                        )}
                      </td>
                      <td className="nw">{post.author.display_name}</td>
                      <td className="pre">{post.body}</td>
                      <td className="nw">{formatAgo(post.posted_at)}</td>
                      <td className="nw">
                        <button
                          type="button"
                          className="btn s m"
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
          </div>

          {(hasPrev || hasNext) && (
            // デザインは 1 ページ分だけ。21 件目より前へ行けるように、表の下にページ送りを置く
            <div className="row pager">
              <button
                type="button"
                className="btn s m"
                disabled={!hasPrev}
                onClick={() => moveOffset(Math.max(offset - PAGE_SIZE, 0))}
              >
                前のページ
              </button>
              <span className="mut">
                {`${offset + 1}〜${Math.min(offset + posts.length, totalCount)}件 / 全 ${totalCount}件`}
              </span>
              <button
                type="button"
                className="btn s m"
                disabled={!hasNext}
                onClick={() => moveOffset(offset + PAGE_SIZE)}
              >
                次のページ
              </button>
            </div>
          )}
        </>
      )}
    </>
  );
}
