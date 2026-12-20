// デザイン(P2-Admin-*.dc.html)のインライン SVG を写したアイコン。アイコンのライブラリは使わない(ADR-0108)
type IconProps = { size?: number };

function Stroke({ size, width, d }: { size: number; width: number; d: string }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={width}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d={d} />
    </svg>
  );
}

/** 管理者ログインの Google ロゴ(P2-Admin-Login) */
export function GoogleIcon({ size = 20 }: IconProps) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" aria-hidden="true">
      <path
        fill="#4285F4"
        d="M23 12.27c0-.82-.07-1.6-.21-2.36H12v4.47h6.17a5.28 5.28 0 01-2.29 3.46v2.87h3.7c2.17-2 3.42-4.94 3.42-8.44z"
      />
      <path
        fill="#34A853"
        d="M12 23.5c3.1 0 5.7-1.03 7.6-2.79l-3.7-2.87c-1.03.69-2.35 1.1-3.9 1.1-3 0-5.54-2.02-6.45-4.74H1.73v2.97A11.5 11.5 0 0012 23.5z"
      />
      <path fill="#FBBC05" d="M5.55 14.2a6.9 6.9 0 010-4.4V6.83H1.73a11.5 11.5 0 000 10.34z" />
      <path
        fill="#EA4335"
        d="M12 5.06c1.69 0 3.2.58 4.4 1.72l3.28-3.28A11.04 11.04 0 0012 .5 11.5 11.5 0 001.73 6.83L5.55 9.8C6.46 7.08 9 5.06 12 5.06z"
      />
    </svg>
  );
}

/** 完了の帯のチェック(P2-Admin-Add-Done) */
export function CheckIcon({ size = 16 }: IconProps) {
  return <Stroke size={size} width={3} d="M5 12l5 5 9-10" />;
}

/** 失敗の帯の「!」(デザインの完了の帯と同じ線の太さで描く) */
export function AlertIcon({ size = 16 }: IconProps) {
  return <Stroke size={size} width={3} d="M12 6v7M12 18h.01" />;
}

/** プロフィールの初期画像の人型(P2-Admin-Profile) */
export function PersonIcon({ size = 36 }: IconProps) {
  return (
    <Stroke
      size={size}
      width={1.5}
      d="M20 21v-2a4 4 0 00-4-4H8a4 4 0 00-4 4v2M12 3a4 4 0 100 8 4 4 0 000-8z"
    />
  );
}

/** 画像の変更(P2-Admin-Profile-Edit) */
export function CameraIcon({ size = 20 }: IconProps) {
  return (
    <Stroke size={size} width={2} d="M4 8h3l2-3h6l2 3h3v11H4zM12 10.5a3 3 0 100 6 3 3 0 000-6z" />
  );
}

/** 変更できない欄の錠(P2-Admin-Profile-Edit) */
export function LockIcon({ size = 14 }: IconProps) {
  return <Stroke size={size} width={2} d="M5 11h14v10H5zM8 11V7a4 4 0 018 0v4" />;
}

/** 検索欄の虫眼鏡(P2-Admin-Events) */
export function SearchIcon({ size = 18 }: IconProps) {
  return <Stroke size={size} width={2} d="M11 4a7 7 0 100 14 7 7 0 000-14zM21 21l-5-5" />;
}

/** 前の月(P2-Admin-Calendar) */
export function ChevronLeftIcon({ size = 18 }: IconProps) {
  return <Stroke size={size} width={2} d="M15 18l-6-6 6-6" />;
}

/** 次の月(P2-Admin-Calendar) */
export function ChevronRightIcon({ size = 18 }: IconProps) {
  return <Stroke size={size} width={2} d="M9 6l6 6-6 6" />;
}
