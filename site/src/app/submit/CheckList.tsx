import type { ReactNode } from "react";
import { shortDate } from "../format";
import { range } from "./time";
import type { Check, Evidence } from "./types";

/** What the checks found: notices first, each opening to the exact times and the usual harmless reason. */
export function CheckList({ checks, timezone, levels, action }: { checks: Check[]; timezone: string; levels?: boolean; action?: (evidence: Evidence, check: Check) => ReactNode }) {
  const ordered = [...checks].sort((a, b) => Number(b.level === "notice") - Number(a.level === "notice"));
  return (
    <ul className="rf-checks">
      {ordered.map((check) => (
        <li key={check.id}>
          <details>
            <summary data-check="">
              {levels && <span className="rf-level" data-level={check.level}>{check.level === "notice" ? "Look" : "Note"}</span>}
              <span className="rf-head">
                {check.title}
                {check.evidence.length > 0 && <span className="rf-fact">{check.evidence[0].text}{check.evidence.length + check.more > 1 && `, and ${check.evidence.length + check.more - 1} more`}</span>}
              </span>
            </summary>
            <div className="rf-check-body">
              <p>{check.explanation}</p>
              <ul>
                {check.evidence.map((e, i) => (
                  <li key={i}>
                    <span>
                      {e.text}
                      <span className="rf-when">{e.start_ms !== null && e.end_ms !== null && e.end_ms > e.start_ms ? range(e.start_ms, e.end_ms, timezone) : e.day ? shortDate(e.day) : ""}</span>
                    </span>
                    {action?.(e, check)}
                  </li>
                ))}
              </ul>
              {check.more > 0 && <p className="ui-caption">{check.more} more not listed.</p>}
              <p className="ui-caption"><strong>Usual harmless reason:</strong> {check.honest}</p>
            </div>
          </details>
        </li>
      ))}
    </ul>
  );
}
