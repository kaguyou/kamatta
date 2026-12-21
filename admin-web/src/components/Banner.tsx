// 操作の結果を出す帯。完了は P2-Admin-Add-Done の緑の帯(.done)、失敗は同じ形の赤(.err)
import type { ReactNode } from "react";
import { AlertIcon, CheckIcon } from "./icons";

type BannerProps = {
  title?: string;
  children?: ReactNode;
  className?: string;
};

/** 完了(role="status")。title があれば太字の 1 行目、children は 2 行目 */
export function DoneBanner({ title, children, className }: BannerProps) {
  return (
    <div className={className ? `done ${className}` : "done"} role="status">
      <span className="ic">
        <CheckIcon />
      </span>
      {title ? (
        <div>
          <b>{title}</b>
          {children != null && <span>{children}</span>}
        </div>
      ) : (
        <div className="tx">{children}</div>
      )}
    </div>
  );
}

/** 失敗(role="alert") */
export function ErrorBanner({ children }: { children: ReactNode }) {
  return (
    <div className="err" role="alert">
      <span className="ic">
        <AlertIcon />
      </span>
      <div>{children}</div>
    </div>
  );
}
