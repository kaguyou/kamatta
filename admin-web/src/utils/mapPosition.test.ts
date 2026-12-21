import { fallbackMapPosition, parseMapPosition } from "./mapPosition";

describe("parseMapPosition(sd37 の建物の位置)", () => {
  it("「x:65,y:55」を横・縦の % として読む", () => {
    expect(parseMapPosition("x:65,y:55")).toEqual({ x: 65, y: 55 });
    expect(parseMapPosition(" x: 12.5 , y: 0 ")).toEqual({ x: 12.5, y: 0 });
  });

  it("100 を超える値は 100 に丸め、読めない値は null", () => {
    expect(parseMapPosition("x:150,y:30")).toEqual({ x: 100, y: 30 });
    expect(parseMapPosition("")).toBeNull();
    expect(parseMapPosition(null)).toBeNull();
    expect(parseMapPosition("35.6,139.7")).toBeNull();
  });

  it("読めないときの並べ方は 3 列", () => {
    expect(fallbackMapPosition(0)).toEqual({ x: 0, y: 0 });
    expect(fallbackMapPosition(2)).toEqual({ x: 100, y: 0 });
    expect(fallbackMapPosition(3)).toEqual({ x: 0, y: 33 });
  });
});
