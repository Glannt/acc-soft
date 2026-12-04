import { isDesktop } from "../api";
import type { AppStatus } from "../types";

interface MastheadProps {
  status: AppStatus | null;
}

function compressPath(path: string): string {
  const parts = path.split(/[\\/]/).filter(Boolean);
  return parts.length > 2 ? `…\\${parts.slice(-2).join("\\")}` : path;
}

export function Masthead({ status }: MastheadProps) {
  const path = status?.databasePath ?? "Đang mở sổ cục bộ…";

  return (
    <header className="masthead">
      <div className="brand">
        <span className="brand-mark" aria-hidden="true">
          <span />
          <span />
          <span />
        </span>
        <span className="brand-copy">
          <span className="brand-kicker">KiotViet · đối soát nội bộ</span>
          <span className="brand-name">Rà soát hóa đơn</span>
        </span>
      </div>

      <div className="runtime" title={path}>
        <span
          className={`runtime-dot ${isDesktop ? "is-local" : "is-preview"}`}
          aria-hidden="true"
        />
        <span className="runtime-label">{isDesktop ? "SQLite cục bộ" : "Bản xem trước"}</span>
        <span className="runtime-path">
          {status ? compressPath(status.databasePath) : "đang mở…"}
        </span>
      </div>
    </header>
  );
}
