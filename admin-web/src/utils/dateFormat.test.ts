import {
  formatAgo,
  formatDateTime,
  formatDay,
  formatEventPeriod,
  formatEventStart,
  formatMonthDayWeek,
  formatTimeRange,
  jstDateKey,
  jstToday,
} from "./dateFormat";

// 2026-11-12 10:00 JST
const NOW = new Date("2026-11-12T01:00:00Z");

describe("dateFormat(デザインの日時の書き方)", () => {
  it("formatDateTime: 今日・昨日・同じ年・別の年を日本時間で書き分ける", () => {
    expect(formatDateTime("2026-11-12T00:30:00Z", NOW)).toBe("今日 09:30");
    // 日本時間では 11/12 00:10(UTC では 11/11)
    expect(formatDateTime("2026-11-11T15:10:00Z", NOW)).toBe("今日 00:10");
    expect(formatDateTime("2026-11-11T09:02:00Z", NOW)).toBe("昨日 18:02");
    expect(formatDateTime("2026-11-09T04:10:00Z", NOW)).toBe("11/9 13:10");
    expect(formatDateTime("2025-12-31T03:00:00Z", NOW)).toBe("2025/12/31 12:00");
    expect(formatDateTime(null, NOW)).toBe("—");
  });

  it("formatDay: 日付だけ(停止済みアカウントの停止日)", () => {
    expect(formatDay("2026-11-12T00:00:00Z", NOW)).toBe("今日");
    expect(formatDay("2026-11-11T00:00:00Z", NOW)).toBe("昨日");
    expect(formatDay("2026-11-06T00:00:00Z", NOW)).toBe("11/6");
  });

  it("formatAgo: 1 時間未満は分、1 日未満は時間、それより前は日時", () => {
    expect(formatAgo("2026-11-12T00:59:40Z", NOW)).toBe("たった今");
    expect(formatAgo("2026-11-12T00:50:00Z", NOW)).toBe("10分前");
    expect(formatAgo("2026-11-11T23:30:00Z", NOW)).toBe("1時間前");
    expect(formatAgo("2026-11-10T01:00:00Z", NOW)).toBe("11/10 10:00");
  });

  it("formatEventStart・formatTimeRange・formatMonthDayWeek", () => {
    expect(formatEventStart("2026-11-12T07:30:00Z")).toBe("11/12 (木) 16:30");
    expect(formatTimeRange("2026-11-14T08:00:00Z", "2026-11-14T10:00:00Z")).toBe("17:00〜19:00");
    expect(formatTimeRange("2026-11-14T13:00:00Z", "2026-11-14T17:00:00Z")).toBe(
      "22:00〜11/15 02:00",
    );
    expect(formatMonthDayWeek(2026, 11, 14)).toBe("11月14日（土）");
    expect(formatEventPeriod("2026-11-12T07:30:00Z", "2026-11-12T09:00:00Z")).toBe(
      "11/12 (木) 16:30〜18:00",
    );
  });

  it("jstDateKey・jstToday は日本時間の日付", () => {
    expect(jstDateKey("2026-11-11T15:10:00Z")).toBe("2026-11-12");
    expect(jstToday(NOW)).toEqual({ year: 2026, month: 11, day: 12 });
  });
});
