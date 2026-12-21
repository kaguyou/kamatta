// イベントカレンダー(sd38)の月の枠。日曜はじまりで、前後の月の日で週を埋める(デザインの .dc.out)
export type DayCell = { year: number; month: number; day: number; out: boolean };

function cellOf(d: Date, out: boolean): DayCell {
  return { year: d.getUTCFullYear(), month: d.getUTCMonth() + 1, day: d.getUTCDate(), out };
}

export function buildMonthCells(year: number, month: number): DayCell[] {
  const firstDow = new Date(Date.UTC(year, month - 1, 1)).getUTCDay();
  const daysInMonth = new Date(Date.UTC(year, month, 0)).getUTCDate();
  const cells: DayCell[] = [];
  for (let i = firstDow; i > 0; i -= 1) {
    cells.push(cellOf(new Date(Date.UTC(year, month - 1, 1 - i)), true));
  }
  for (let day = 1; day <= daysInMonth; day += 1) {
    cells.push({ year, month, day, out: false });
  }
  for (let next = 1; cells.length % 7 !== 0; next += 1) {
    cells.push(cellOf(new Date(Date.UTC(year, month, next)), true));
  }
  return cells;
}

/** 「YYYY-MM-DD」(dateFormat.ts の jstDateKey と同じ形) */
export function cellKey(c: { year: number; month: number; day: number }): string {
  return `${c.year}-${String(c.month).padStart(2, "0")}-${String(c.day).padStart(2, "0")}`;
}
