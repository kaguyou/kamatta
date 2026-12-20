import { countCodePoints } from "./textLength";

describe("countCodePoints", () => {
  it("ASCII・日本語・絵文字(サロゲートペア)をコードポイント単位で数える", () => {
    expect(countCodePoints("")).toBe(0);
    expect(countCodePoints("abcあいう")).toBe(6);
    // 絵文字 1 文字は UTF-16(.length)では 2 だがコードポイントでは 1
    const emoji = "😀";
    expect(emoji.length).toBe(2);
    expect(countCodePoints(emoji)).toBe(1);
    expect(countCodePoints(emoji.repeat(100))).toBe(100);
    expect(countCodePoints(`管理者${emoji}太郎`)).toBe(6);
  });
});
