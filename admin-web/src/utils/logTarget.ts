// ログ閲覧(sd29)の「対象」を、デザイン(P2-Admin-Logs・P2-Admin-Logs-Admin)の「投稿 #1042」の形で書く。
// 種類の名前は管理者操作ログ(docs/design-docs/admin-operation-log-targets.md)と
// ユーザー操作ログ(docs/design-docs/user-operation-types.md、backend の user_log_target)の両方に使う
const TARGET_LABELS: Record<string, string> = {
  admin: "管理者",
  permission_request: "権限申請",
  user: "アカウント",
  report: "通報",
  post: "投稿",
  event: "イベント",
  facility: "施設",
  facility_use_plan: "施設利用予定",
  question: "質問",
  direct_message: "メッセージ",
  schedule: "予定",
};

/** 対象の無い操作(ログイン・プロフィールの編集など)は「なし」 */
export function formatLogTarget(
  targetType: string | null | undefined,
  targetId: number | null | undefined,
): string {
  if (!targetType || targetId == null) return "なし";
  return `${TARGET_LABELS[targetType] ?? targetType} #${targetId}`;
}
