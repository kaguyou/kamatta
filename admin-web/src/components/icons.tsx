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
