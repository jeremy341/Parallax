"use client";

// The repository and demo links. Opening one is noted, and the page says so.
import { isWebLink } from "@/lib/safeUrl";
import { buttonClass, Glyph } from "../ui";
import { useDesk } from "./DeskState";

function Link_({ what, url, label, glyph }: { what: "repo" | "demo"; url: string | null; label: string; glyph: string }) {
  const { markOpened } = useDesk();
  if (!url) return <span className="hc-badge" data-tone="warning">No {label.toLowerCase()}</span>;
  if (!isWebLink(url)) return <span className="hc-muted break-all">{label}: {url}</span>;
  return (
    <a className={buttonClass("outline")} href={url} target="_blank" rel="noopener noreferrer" data-link={what}
      onClick={() => markOpened(what)} onAuxClick={() => markOpened(what)}>
      <Glyph name={glyph} size={18} />
      {label}
    </a>
  );
}

export function Links() {
  const { w } = useDesk();
  return (
    <div className="flex flex-col gap-2">
      <div className="flex flex-wrap gap-2">
        <Link_ what="repo" url={w.repo_url} label="Repository" glyph="code" />
        <Link_ what="demo" url={w.demo_url} label="Demo" glyph="link" />
      </div>
      <p className="hc-muted text-xs">Leads can see whether you opened these and how long this page was in front of you.</p>
    </div>
  );
}
