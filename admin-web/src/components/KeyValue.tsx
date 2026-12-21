// 見出しと値の 1 行(P2-Admin-Report-Detail の「理由」「通報者」、P2-Admin-Profile の「メールアドレス」)
import type { ReactNode } from "react";

type KeyValueProps = {
  label: string;
  /** 見出しの幅。通報詳細は 64px、プロフィールは 96px */
  width?: number;
  children: ReactNode;
};

export function KeyValue({ label, width = 64, children }: KeyValueProps) {
  return (
    <div className="row">
      <span className="mut k" style={{ width }}>
        {label}
      </span>
      <span className="t v">{children}</span>
    </div>
  );
}
