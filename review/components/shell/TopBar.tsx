import Link from "next/link";
import type { ReactNode } from "react";
import { Mark } from "../Mark";

export function TopBar({ start, middle, end }: { start?: ReactNode; middle?: ReactNode; end?: ReactNode }) {
  return (
    <header className="rv-topbar">
      {start}
      <Link href="/" className="rv-brand" aria-label="Parallax Review">
        <Mark />
        Parallax <span>Review</span>
      </Link>
      <div className="rv-topbar-mid">{middle}</div>
      {end && <div className="rv-topbar-end">{end}</div>}
    </header>
  );
}
