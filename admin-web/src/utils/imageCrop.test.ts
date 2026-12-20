import { resolveAdminMediaUrl } from "../api/client";
import {
  computeCenterSquareCrop,
  MAX_ADMIN_PROFILE_IMAGE_BYTES,
  validateAdminProfileImageFile,
} from "./imageCrop";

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
