// 学内マップ(sd37)の建物の位置。buildings.map_position は「x:65,y:55」(横・縦の %)。読めなければ null
export function parseMapPosition(
  value: string | null | undefined,
): { x: number; y: number } | null {
  if (!value) return null;
  const m = /^\s*x\s*:\s*(\d+(?:\.\d+)?)\s*,\s*y\s*:\s*(\d+(?:\.\d+)?)\s*$/.exec(value);
  if (!m) return null;
  const clamp = (n: number) => Math.min(100, Math.max(0, n));
  return { x: clamp(Number(m[1])), y: clamp(Number(m[2])) };
}

/** 位置が読めない建物は、3 列で左上から順に並べる */
export function fallbackMapPosition(index: number): { x: number; y: number } {
  return { x: (index % 3) * 50, y: Math.min(100, Math.floor(index / 3) * 33) };
}
