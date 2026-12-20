// sd35 管理者プロフィール編集の画像検証(JPG/PNG・5 MB 以下)と中央正方形切り抜き(Canvas)。

export const MAX_ADMIN_PROFILE_IMAGE_BYTES = 5 * 1024 * 1024;
export const ALLOWED_ADMIN_PROFILE_IMAGE_TYPES = ["image/jpeg", "image/png"] as const;

export type AdminProfileImageMime = (typeof ALLOWED_ADMIN_PROFILE_IMAGE_TYPES)[number];

export type SquareCropRect = {
  sx: number;
  sy: number;
  size: number;
};

export type CroppedSquareImage = {
  blob: Blob;
  contentType: AdminProfileImageMime;
  sizeBytes: number;
  previewUrl: string;
};

/** sd35-8・10: 選んだ画像ファイルの形式(JPG/PNG)とサイズ(1〜5 MB)を確認する。問題なければ null。 */
export function validateAdminProfileImageFile(file: { type: string; size: number }): string | null {
  const mime = file.type.trim().toLowerCase();
  if (mime !== "image/jpeg" && mime !== "image/png") {
    return "JPG または PNG 形式の画像を選んでください。";
  }
  if (file.size <= 0) {
    return "空の画像ファイルは使えません。";
  }
  if (file.size > MAX_ADMIN_PROFILE_IMAGE_BYTES) {
    return "画像ファイルは 5 MB 以下にしてください。";
  }
  return null;
}

/** sd35-9: 画像の中央を正方形に切り抜く矩形を計算する。 */
export function computeCenterSquareCrop(width: number, height: number): SquareCropRect {
  const size = Math.min(width, height);
  const sx = Math.floor((width - size) / 2);
  const sy = Math.floor((height - size) / 2);
  return { sx, sy, size };
}

/**
 * sd35-9: 選んだ画像の中央を正方形に切り抜き、アップロード用の Blob とプレビュー用 data URL を返す。
 * 対話的なドラッグ切抜 UI の代わりに中央自動切り抜きを採用している(計画書記載)。
 */
export async function cropImageToSquare(file: File): Promise<CroppedSquareImage> {
  const mime: AdminProfileImageMime =
    file.type.trim().toLowerCase() === "image/png" ? "image/png" : "image/jpeg";
  const objectUrl = URL.createObjectURL(file);
  try {
    const img = await loadImage(objectUrl);
    if (img.naturalWidth <= 0 || img.naturalHeight <= 0) {
      throw new Error("画像を読み込めませんでした。別の画像を選んでください。");
    }
    const { sx, sy, size } = computeCenterSquareCrop(img.naturalWidth, img.naturalHeight);
    const canvas = document.createElement("canvas");
    canvas.width = size;
    canvas.height = size;
    const ctx = canvas.getContext("2d");
    if (!ctx) {
      throw new Error("画像の切り抜き処理に対応していないブラウザです。");
    }
    ctx.drawImage(img, sx, sy, size, size, 0, 0, size, size);

    const quality = mime === "image/jpeg" ? 0.92 : undefined;
    const blob = await canvasToBlob(canvas, mime, quality);
    if (blob.size <= 0 || blob.size > MAX_ADMIN_PROFILE_IMAGE_BYTES) {
      throw new Error("切り抜き後の画像が 5 MB を超えました。別の画像を選んでください。");
    }
    const previewUrl = canvas.toDataURL(mime, quality);
    return {
      blob,
      contentType: mime,
      sizeBytes: blob.size,
      previewUrl,
    };
  } finally {
    URL.revokeObjectURL(objectUrl);
  }
}

function loadImage(src: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.onload = () => resolve(img);
    img.onerror = () => reject(new Error("画像を読み込めませんでした。"));
    img.src = src;
  });
}

function canvasToBlob(
  canvas: HTMLCanvasElement,
  type: AdminProfileImageMime,
  quality?: number,
): Promise<Blob> {
  return new Promise((resolve, reject) => {
    canvas.toBlob(
      (blob) => {
        if (blob) {
          resolve(blob);
        } else {
          reject(new Error("画像の変換に失敗しました。"));
        }
      },
      type,
      quality,
    );
  });
}
