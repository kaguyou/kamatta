// ダイアログ。P2-Admin-List-Suspend・P2-Admin-Logout-Confirm の .ov(暗い幕)と .dl(白い箱)
import { useEffect, useId, useRef, type ReactNode } from "react";

type DialogProps = {
  title: ReactNode;
  /** 箱の幅: sm = 400px(ログアウト確認)、既定 = 480px(停止申請)、lg = 560px(詳細) */
  size?: "sm" | "md" | "lg";
  onClose?: () => void;
  /** 見出しと別の名前で読ませたいとき(例: 見出しはイベント名、名前は「イベント詳細」) */
  label?: string;
  children: ReactNode;
};

export function Dialog({ title, size = "md", onClose, label, children }: DialogProps) {
  const titleId = useId();
  const boxRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    boxRef.current?.focus();
  }, []);

  return (
    <div className="ov">
      <div
        ref={boxRef}
        className={size === "md" ? "dl" : `dl ${size}`}
        role="dialog"
        aria-modal="true"
        aria-labelledby={label ? undefined : titleId}
        aria-label={label}
        tabIndex={-1}
        onKeyDown={(e) => {
          if (e.key === "Escape" && onClose) onClose();
        }}
      >
        <h2 id={titleId}>{title}</h2>
        {children}
      </div>
    </div>
  );
}
