import { buildMonthCells, cellKey } from "./calendarCells";

describe("buildMonthCells(sd38 の月の枠)", () => {
  it("2026年11月はデザインどおり 11/1(日)から 12/5(土)までの 5 週 35 マス", () => {
    const cells = buildMonthCells(2026, 11);
    expect(cells).toHaveLength(35);
    expect(cells[0]).toEqual({ year: 2026, month: 11, day: 1, out: false });
    expect(cells[29]).toEqual({ year: 2026, month: 11, day: 30, out: false });
    expect(cells.slice(30).map((c) => [c.month, c.day, c.out])).toEqual([
      [12, 1, true],
      [12, 2, true],
      [12, 3, true],
      [12, 4, true],
      [12, 5, true],
    ]);
  });

  it("月の頭が日曜でなければ前の月の日で埋め、年をまたぐ", () => {
    // 2027年1月1日は金曜
    const cells = buildMonthCells(2027, 1);
    expect(cells.slice(0, 5).map((c) => cellKey(c))).toEqual([
      "2026-12-27",
      "2026-12-28",
      "2026-12-29",
      "2026-12-30",
      "2026-12-31",
    ]);
    expect(cells[0].out).toBe(true);
    expect(cells[5]).toEqual({ year: 2027, month: 1, day: 1, out: false });
    expect(cells.length % 7).toBe(0);
  });
});
