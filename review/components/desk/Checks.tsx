// Parallax's fixed rules. A flag is a reason to look, never a verdict, so the usual harmless reason stands beside each.
import { dayLabel, clock, sameText } from "@/lib/desk/time";
import { date } from "@/lib/format";
import type { Check, Workspace } from "@/lib/types";
import { Badge } from "../ui";
import { Section } from "./parts";

function Item({ check, timezone }: { check: Check; timezone: string | null }) {
  return (
    <li className="dk-check" data-level={check.level}>
      <p className="dk-check-title">
        <Badge tone={check.level === "notice" ? "warning" : "neutral"}>{check.level === "notice" ? "Look" : "Note"}</Badge>
        <strong>{check.title}</strong>
      </p>
      <p>{check.explanation}</p>
      <p className="hc-muted">Often harmless: {check.honest}</p>
      {check.evidence.length > 0 && (
        <ul className="dk-evidence">
          {sameText(check.evidence).map((group, i) => (
            <li key={i}>
              <span>{group.text}</span>
              <ul>
                {group.items.map((e, at) => (
                  <li key={at} className="hc-mono">
                    {e.day ? dayLabel(e.day) : ""}
                    {e.start_ms !== null && ` ${clock(e.start_ms, timezone)}`}
                    {e.end_ms !== null && ` to ${clock(e.end_ms, timezone)}`}
                  </li>
                ))}
              </ul>
            </li>
          ))}
          {check.more > 0 && <li className="hc-muted">and {check.more} more</li>}
        </ul>
      )}
    </li>
  );
}

export function Checks({ w }: { w: Workspace }) {
  if (!w.connected) return null;
  const sorted = [...w.checks].sort((a, b) => Number(b.level === "notice") - Number(a.level === "notice"));
  return (
    <Section title="Parallax checks" aside={w.checked_ms ? <span className="hc-muted text-xs">run {date(w.checked_ms)}</span> : null}>
      {sorted.length === 0 && <p className="hc-muted text-sm">Nothing to look at.</p>}
      <ul className="flex flex-col gap-2">{sorted.map((check) => <Item key={check.id} check={check} timezone={w.person.timezone} />)}</ul>
      {w.clear.length > 0 && (
        <details className="text-sm">
          <summary>{w.clear.length} {w.clear.length === 1 ? "check" : "checks"} passed</summary>
          <ul className="dk-passed">{w.clear.map((c) => <li key={c.id}>{c.title}</li>)}</ul>
        </details>
      )}
    </Section>
  );
}
