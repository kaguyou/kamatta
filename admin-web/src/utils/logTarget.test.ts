import { formatLogTarget } from "./logTarget";

describe("formatLogTarget(sd29 の「対象」)", () => {
  it("デザインどおり「種類 #ID」で書く", () => {
    expect(formatLogTarget("post", 1042)).toBe("投稿 #1042");
    expect(formatLogTarget("event", 212)).toBe("イベント #212");
    expect(formatLogTarget("user", 21)).toBe("アカウント #21");
    expect(formatLogTarget("permission_request", 3)).toBe("権限申請 #3");
    expect(formatLogTarget("direct_message", 75)).toBe("メッセージ #75");
    expect(formatLogTarget("facility_use_plan", 4)).toBe("施設利用予定 #4");
  });

  it("対象が無ければ「なし」、知らない種類はそのまま書く", () => {
    expect(formatLogTarget(null, null)).toBe("なし");
    expect(formatLogTarget("post", null)).toBe("なし");
    expect(formatLogTarget("something_new", 5)).toBe("something_new #5");
  });
});
