// 日時の書き方をデザイン(P2-Admin-*)に合わせる。backend は UTC の `Z` で返すので、すべて日本時間で数える
const JST_OFFSET_MS = 9 * 60 * 60 * 1000;
const DAY_MS = 24 * 60 * 60 * 1000;
const WEEKDAYS = ["日", "月", "火", "水", "木", "金", "土"];

type JstParts = { y: number; m: number; d: number; hh: string; mm: string; dow: number };

function jstParts(ms: number): JstParts {
  const j = new Date(ms + JST_OFFSET_MS);
  return {
    y: j.getUTCFullYear(),
    m: j.getUTCMonth() + 1,
    d: j.getUTCDate(),
    hh: String(j.getUTCHours()).padStart(2, "0"),
    mm: String(j.getUTCMinutes()).padStart(2, "0"),
    dow: j.getUTCDay(),
  };
}

/** 日本時間の暦日の通し番号(日の差を数えるため) */
function jstDayIndex(ms: number): number {
  return Math.floor((ms + JST_OFFSET_MS) / DAY_MS);
}

function parse(iso: string | null | undefined): number | null {
  if (!iso) return null;
  const ms = Date.parse(iso);
  return Number.isNaN(ms) ? null : ms;
}

/** 「今日」「昨日」「11/6」(年が違えば「2025/11/6」) */
export function formatDay(iso: string | null | undefined, now: Date = new Date()): string {
  const ms = parse(iso);
  if (ms == null) return iso ?? "—";
  const diff = jstDayIndex(now.getTime()) - jstDayIndex(ms);
  if (diff === 0) return "今日";
  if (diff === 1) return "昨日";
  const p = jstParts(ms);
  return p.y === jstParts(now.getTime()).y ? `${p.m}/${p.d}` : `${p.y}/${p.m}/${p.d}`;
}

/** 「今日 09:30」「昨日 18:02」「11/9 13:10」(ログ閲覧・権限申請・通報など) */
export function formatDateTime(iso: string | null | undefined, now: Date = new Date()): string {
  const ms = parse(iso);
  if (ms == null) return iso ?? "—";
  const p = jstParts(ms);
  return `${formatDay(iso, now)} ${p.hh}:${p.mm}`;
}

/** 「10分前」「1時間前」(タイムライン・学内マップ)。1 日以上前は formatDateTime と同じ */
export function formatAgo(iso: string | null | undefined, now: Date = new Date()): string {
  const ms = parse(iso);
  if (ms == null) return iso ?? "—";
  const minutes = Math.floor((now.getTime() - ms) / 60000);
  if (minutes < 1) return "たった今";
  if (minutes < 60) return `${minutes}分前`;
  if (minutes < 24 * 60) return `${Math.floor(minutes / 60)}時間前`;
  return formatDateTime(iso, now);
}

/** 「11/12 (木) 16:30」(イベント一覧の日時) */
export function formatEventStart(iso: string | null | undefined): string {
  const ms = parse(iso);
  if (ms == null) return iso ?? "—";
  const p = jstParts(ms);
  return `${p.m}/${p.d} (${WEEKDAYS[p.dow]}) ${p.hh}:${p.mm}`;
}

/** 「17:00〜19:00」。日をまたぐときは終わりに日付を付ける(「22:00〜11/13 02:00」) */
export function formatTimeRange(
  startIso: string | null | undefined,
  endIso: string | null | undefined,
): string {
  const s = parse(startIso);
  const e = parse(endIso);
  if (s == null || e == null) return "—";
  const sp = jstParts(s);
  const ep = jstParts(e);
  const end =
    jstDayIndex(s) === jstDayIndex(e) ? `${ep.hh}:${ep.mm}` : `${ep.m}/${ep.d} ${ep.hh}:${ep.mm}`;
  return `${sp.hh}:${sp.mm}〜${end}`;
}

/** 「11/12 (木) 16:30〜18:00」(イベントの詳細) */
export function formatEventPeriod(
  startIso: string | null | undefined,
  endIso: string | null | undefined,
): string {
  const range = formatTimeRange(startIso, endIso);
  if (range === "—") return "—";
  return `${formatEventStart(startIso)}〜${range.slice(range.indexOf("〜") + 1)}`;
}

/** 「11月14日（金）」(カレンダーの右欄の見出し) */
export function formatMonthDayWeek(year: number, month: number, day: number): string {
  const dow = new Date(Date.UTC(year, month - 1, day)).getUTCDay();
  return `${month}月${day}日（${WEEKDAYS[dow]}）`;
}

/** 日本時間の「YYYY-MM-DD」(カレンダーで日ごとに分ける鍵) */
export function jstDateKey(iso: string): string {
  const ms = parse(iso);
  if (ms == null) return "";
  const p = jstParts(ms);
  return `${p.y}-${String(p.m).padStart(2, "0")}-${String(p.d).padStart(2, "0")}`;
}

/** 日本時間の今日の年・月・日 */
export function jstToday(now: Date = new Date()): { year: number; month: number; day: number } {
  const p = jstParts(now.getTime());
  return { year: p.y, month: p.m, day: p.d };
}
