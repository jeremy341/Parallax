// The commits this person's computers saw, by day, with whether GitHub has the same.
import { byDay, clock, dayLabel } from "@/lib/desk/time";
import { isWebLink } from "@/lib/safeUrl";
import type { Workspace } from "@/lib/types";
import { Badge, EmptyState, type Tone } from "../ui";

const GITHUB: Record<string, [string, Tone]> = { match: ["On GitHub", "success"], differ: ["Differs", "warning"], missing: ["Not on GitHub", "danger"] };
// The line `large_commit` draws: more added lines than this in one commit.
const LARGE = 3000;

export function CommitsTab({ w }: { w: Workspace }) {
  if (!w.commits.length) return <EmptyState title="No commits seen">Nothing was committed in these dates on a computer Parallax tracks.</EmptyState>;
  const tz = w.person.timezone;
  return (
    <div className="flex flex-col gap-3">
      {byDay(w.commits, (c) => c.at_ms, tz).map(([day, commits]) => (
        <div key={day}>
          <h4 className="dk-label">{dayLabel(day)}</h4>
          <ul className="dk-rows">
            {commits.map((c) => {
              const state = c.github ? GITHUB[c.github] : null;
              return (
                <li key={c.sha} className="dk-commit">
                  <span className="hc-mono">
                    {isWebLink(c.url) ? <a className="hc-link" href={c.url!} target="_blank" rel="noopener noreferrer">{c.sha.slice(0, 7)}</a> : c.sha.slice(0, 7)}
                  </span>
                  <span className="hc-muted">{clock(c.at_ms, tz)}</span>
                  <span className="dk-grow">{c.project} · {c.files} {c.files === 1 ? "file" : "files"}</span>
                  <span className="hc-mono"><span className="dk-add">+{c.added}</span> <span className="dk-del">-{c.removed}</span></span>
                  {c.added > LARGE && <Badge tone="warning">Large</Badge>}
                  {state && <Badge tone={state[1]}>{state[0]}</Badge>}
                </li>
              );
            })}
          </ul>
        </div>
      ))}
      {w.commits_more > 0 && <p className="hc-muted text-sm">{w.commits_more} older commits are not listed.</p>}
    </div>
  );
}
