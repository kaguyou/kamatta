// 文字数を backend(Rust の `chars().count()`)と同じく Unicode コードポイント数で数える。
// JavaScript の `string.length` や HTML の `maxLength` は UTF-16 単位なので、絵文字(サロゲートペア)が 2 文字になる。
export function countCodePoints(text: string): number {
  return Array.from(text).length;
}
