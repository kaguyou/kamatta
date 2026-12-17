// sd27 検索画面（管理者）・sd28 タイムライン画面（管理者）の API クライアント
import { apiRequest } from "./client";
import type { AdminUserState, PostMediaItem } from "./reports";

export type AdminSearchUserItem = {
  user_id: number;
  display_name: string | null;
  email: string;
  user_type: "student" | "staff";
  student_number: string | null;
  generation: number;
  college: string | null;
  department_name: string | null;
  grade: number | null;
  bio: string | null;
  state: AdminUserState;
  suspend_reason: string | null;
  suspended_at: string | null;
  created_at: string;
};

export type AdminPostAuthor = {
  user_id: number;
  display_name: string;
  user_type: "student" | "staff";
  college: string | null;
  department_name: string | null;
  grade: number | null;
  icon_url: string | null;
};

export type AdminPostPoll = {
  options: { sort_order: number; option_text: string; vote_count: number }[];
  total_votes: number;
  my_vote: number | null;
};

export type AdminPostItem = {
  post_id: number;
  reply_to_id: number | null;
  author: AdminPostAuthor;
  author_email: string;
  author_state: AdminUserState;
  body: string;
  place: string | null;
  visibility: "whole_campus" | "selected_departments";
  visibility_department_names: string[];
  posted_at: string;
  updated_at: string | null;
  is_edited: boolean;
  is_pinned: boolean;
  like_count: number;
  share_count: number;
  comment_count: number;
  media: PostMediaItem[];
  poll: AdminPostPoll | null;
};

export type AdminTimelineOutcome = {
  posts: AdminPostItem[];
  total_count: number;
  limit: number;
  offset: number;
};

export type AdminPostDetailOutcome = {
  post: AdminPostItem;
  comments: AdminPostItem[];
};

export async function searchAdminUsers(
  keyword: string,
  limit = 50,
  offset = 0,
): Promise<AdminSearchUserItem[]> {
  const params = new URLSearchParams({
    q: keyword,
    limit: String(limit),
    offset: String(offset),
  });
  const data = await apiRequest<{ users: AdminSearchUserItem[] }>(
    `/admin/search/users?${params.toString()}`,
  );
  return data.users;
}

export async function searchAdminPosts(
  keyword: string,
  limit = 50,
  offset = 0,
): Promise<AdminPostItem[]> {
  const params = new URLSearchParams({
    q: keyword,
    limit: String(limit),
    offset: String(offset),
  });
  const data = await apiRequest<{ posts: AdminPostItem[] }>(
    `/admin/search/posts?${params.toString()}`,
  );
  return data.posts;
}

export async function fetchAdminTimeline(limit = 20, offset = 0): Promise<AdminTimelineOutcome> {
  return apiRequest<AdminTimelineOutcome>(`/admin/posts?limit=${limit}&offset=${offset}`);
}

export async function fetchAdminPostDetail(postId: number): Promise<AdminPostDetailOutcome> {
  return apiRequest<AdminPostDetailOutcome>(`/admin/posts/${postId}`);
}
