import { resolveAdminMediaUrl } from "../api/client";
import {
  computeCenterSquareCrop,
  computeSquareOutputSize,
  cropImageToSquare,
  MAX_ADMIN_PROFILE_IMAGE_BYTES,
  ADMIN_PROFILE_IMAGE_CROP_EDGE_PX,
  validateAdminProfileImageFile,
} from "./imageCrop";

type FakeCanvasRecord = {
  width: number;
  height: number;
  drawImageArgs: unknown[] | null;
  blobType: string | null;
  smoothingQuality: string | null;
};

/**
 * jsdom には画像の読み込みと Canvas の描画が無いので、Image と canvas を差し替える。
 * 描いた大きさ・drawImage の引数・toBlob の形式を記録し、出力の大きさは「一辺 × 一辺 × 4 バイト」とする
 * (縮めずに描くと大きな画像ほど 5 MB を超える、という本物の振る舞いに合わせる)。
 */
function stubImageAndCanvas(naturalWidth: number, naturalHeight: number): FakeCanvasRecord {
  const record: FakeCanvasRecord = {
    width: 0,
    height: 0,
    drawImageArgs: null,
    blobType: null,
    smoothingQuality: null,
  };
  class FakeImage {
    naturalWidth = naturalWidth;
    naturalHeight = naturalHeight;
    onload: (() => void) | null = null;
    onerror: (() => void) | null = null;
    set src(_value: string) {
      queueMicrotask(() => this.onload?.());
    }
  }
  vi.stubGlobal("Image", FakeImage);
  vi.spyOn(URL, "createObjectURL").mockReturnValue("blob:fake");
  vi.spyOn(URL, "revokeObjectURL").mockImplementation(() => undefined);
  const realCreateElement = document.createElement.bind(document);
  vi.spyOn(document, "createElement").mockImplementation(((tag: string) => {
    if (tag !== "canvas") {
      return realCreateElement(tag);
    }
    const ctx = {
      imageSmoothingEnabled: false,
      set imageSmoothingQuality(v: string) {
        record.smoothingQuality = v;
      },
      drawImage: (...args: unknown[]) => {
        record.drawImageArgs = args;
      },
    };
    const canvas = {
      set width(v: number) {
        record.width = v;
      },
      get width() {
        return record.width;
      },
      set height(v: number) {
        record.height = v;
      },
      get height() {
        return record.height;
      },
      getContext: () => ctx,
      toBlob: (cb: (b: Blob | null) => void, type: string) => {
        record.blobType = type;
        const bytes = record.width * record.height * 4;
        const blob = new Blob([], { type });
        Object.defineProperty(blob, "size", { value: bytes });
        cb(blob);
      },
      toDataURL: (type: string) => `data:${type};base64,AAAA`,
    };
    return canvas as unknown as HTMLCanvasElement;
  }) as typeof document.createElement);
  return record;
}

describe("imageCrop & resolveAdminMediaUrl", () => {
  it("sd35: JPG/PNG かつ 5 MB 以下だけを許可する", () => {
    expect(validateAdminProfileImageFile({ type: "image/jpeg", size: 1024 })).toBeNull();
    expect(
      validateAdminProfileImageFile({ type: "Image/PNG", size: MAX_ADMIN_PROFILE_IMAGE_BYTES }),
    ).toBeNull();
    expect(validateAdminProfileImageFile({ type: "image/webp", size: 1024 })).toContain(
      "JPG または PNG",
    );
    expect(validateAdminProfileImageFile({ type: "image/gif", size: 1024 })).toContain(
      "JPG または PNG",
    );
    expect(validateAdminProfileImageFile({ type: "image/png", size: 0 })).toContain("空の画像");
    expect(
      validateAdminProfileImageFile({
        type: "image/jpeg",
        size: MAX_ADMIN_PROFILE_IMAGE_BYTES + 1,
      }),
    ).toContain("5 MB 以下");
  });

  it("sd35: 横長・縦長・正方形画像の中央正方形切り抜き矩形を正しく計算する", () => {
    expect(computeCenterSquareCrop(800, 400)).toEqual({ sx: 200, sy: 0, size: 400 });
    expect(computeCenterSquareCrop(300, 500)).toEqual({ sx: 0, sy: 100, size: 300 });
    expect(computeCenterSquareCrop(256, 256)).toEqual({ sx: 0, sy: 0, size: 256 });
  });

  it("sd35: 切り抜いた正方形の一辺は 1024 px まで縮め、小さい画像は拡大しない", () => {
    expect(ADMIN_PROFILE_IMAGE_CROP_EDGE_PX).toBe(1024);
    expect(computeSquareOutputSize(4000)).toBe(1024);
    expect(computeSquareOutputSize(1024)).toBe(1024);
    expect(computeSquareOutputSize(300)).toBe(300);
  });

  describe("cropImageToSquare(大きな画像)", () => {
    afterEach(() => {
      vi.unstubAllGlobals();
      vi.restoreAllMocks();
    });

    it("sd35: 6000×4000 の JPG は中央 4000×4000 を 1024×1024 の JPG に縮めて 5 MB 以下にする", async () => {
      const record = stubImageAndCanvas(6000, 4000);
      const file = new File(["x"], "big.jpg", { type: "image/jpeg" });

      const cropped = await cropImageToSquare(file);

      expect(record.width).toBe(1024);
      expect(record.height).toBe(1024);
      expect(record.drawImageArgs?.slice(1)).toEqual([1000, 0, 4000, 4000, 0, 0, 1024, 1024]);
      expect(record.smoothingQuality).toBe("high");
      expect(record.blobType).toBe("image/jpeg");
      expect(cropped.contentType).toBe("image/jpeg");
      expect(cropped.previewUrl.startsWith("data:image/jpeg")).toBe(true);
      expect(cropped.sizeBytes).toBeLessThanOrEqual(MAX_ADMIN_PROFILE_IMAGE_BYTES);
    });

    it("sd35: 3000×5000 の PNG は正方形のまま 1024×1024 の PNG にする", async () => {
      const record = stubImageAndCanvas(3000, 5000);
      const file = new File(["x"], "tall.png", { type: "image/png" });

      const cropped = await cropImageToSquare(file);

      expect(record.width).toBe(1024);
      expect(record.height).toBe(1024);
      expect(record.drawImageArgs?.slice(1)).toEqual([0, 1000, 3000, 3000, 0, 0, 1024, 1024]);
      expect(record.blobType).toBe("image/png");
      expect(cropped.contentType).toBe("image/png");
      expect(cropped.sizeBytes).toBe(1024 * 1024 * 4);
      expect(cropped.sizeBytes).toBeLessThanOrEqual(MAX_ADMIN_PROFILE_IMAGE_BYTES);
    });

    it("sd35: 1024 px より小さい画像は元の大きさのまま切り抜く", async () => {
      const record = stubImageAndCanvas(800, 600);
      const file = new File(["x"], "small.png", { type: "image/png" });

      await cropImageToSquare(file);

      expect(record.width).toBe(600);
      expect(record.drawImageArgs?.slice(1)).toEqual([100, 0, 600, 600, 0, 0, 600, 600]);
    });
  });

  it("開発用ローカルストレージの相対 URL に /api を補い絶対 URL や data URL はそのまま返す", () => {
    expect(resolveAdminMediaUrl("/dev/media/files/tok1")).toBe("/api/dev/media/files/tok1");
    expect(resolveAdminMediaUrl("/dev/media/upload/tok2")).toBe("/api/dev/media/upload/tok2");
    expect(resolveAdminMediaUrl("/api/dev/media/files/tok1")).toBe("/api/dev/media/files/tok1");
    expect(resolveAdminMediaUrl("https://storage.example/a.png")).toBe(
      "https://storage.example/a.png",
    );
    expect(resolveAdminMediaUrl("data:image/png;base64,abc")).toBe("data:image/png;base64,abc");
  });
});
