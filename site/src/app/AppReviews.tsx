// Under Connected apps: what a program's reviewers answered about work it sent in.
import { useEffect, useState } from "react";
import { useGet } from "./programs/api";
import { statusWord } from "./programs/logic";
import { StatusChip } from "./programs/parts";
import { date, range, when } from "./programs/time";
import type { Check, Decision, Status } from "./programs/types";
import { duration } from "./format";
import { reviewState, type ReviewState } from "./review-state";
import { Button } from "./ui/Button";
import "./programs/review.css";

interface Review extends ReviewState {
  program: string | { slug: string; name: string };
  title: string;
  status: Status;
  claimed_secs: number;
  approved_secs: number | null;
  submitted_ms: number;
  decision: (Omit<Decision, "checks"> & { checks: (Pick<Check, "id" | "title" | "explanation" | "honest"> & Partial<Pick<Check, "evidence">>)[] }) | null;
  appeal: { at_ms: number; text: string; answered_ms: number | null } | null;
}

export function AppReviews({ timezone, removed = 0 }: { timezone: string; removed?: number }) {
  const [load, reload] = useGet<{ reviews: Review[] }>("/api/app/apps/reviews");
  // Removing a program changes what its reviews say.
  useEffect(() => { if (removed) reload(); }, [removed, reload]);
  if (load.state === "loading" || load.state === "missing" || load.state === "signed-out") return null;
  if (load.state === "error") {
    return <div className="grid justify-items-start gap-2" role="alert"><p className="ui-caption">Couldn't load your reviews.</p><Button onClick={reload}>Try again</Button></div>;
  }
  if (!load.data.reviews.length) return null;
  return (
    <section aria-labelledby="app-reviews-title" className="mt-3 border-t border-line pt-4">
      <h3 id="app-reviews-title" className="ui-widget-title">Reviews</h3>
      <ul className="settings-list">
        {load.data.reviews.map((review) => <Item key={`${review.submitted_ms}-${review.title}`} review={review} timezone={timezone} />)}
      </ul>
    </section>
  );
}

function Item({ review, timezone }: { review: Review; timezone: string }) {
  const [open, setOpen] = useState(false);
  const program = typeof review.program === "string" ? review.program : review.program.name;
  const d = review.decision;
  const { undecided, label, until } = reviewState(review);
  return (
    <li className="py-3">
      <div className="flex flex-wrap items-start justify-between gap-2">
        <div className="min-w-0">
          <p className="ui-label break-words">{review.title}</p>
          <p className="ui-caption">
            {program} · sent {date(review.submitted_ms, timezone)} · {review.status === "approved" && review.approved_secs !== null
              ? `${duration(review.approved_secs)} approved of ${duration(review.claimed_secs)}`
              : `${duration(review.claimed_secs)} claimed`}
          </p>
        </div>
        <StatusChip status={review.status} label={label ?? statusWord(review.status)} />
      </div>
      {d && (
        <details className="disclosure" open={open} onToggle={(e) => setOpen(e.currentTarget.open)}>
          <summary>{undecided ? "Earlier answer" : "What they said"}</summary>
          <div className="rf-stack">
            {d.message && <blockquote className="rf-quote">{d.message}</blockquote>}
            {d.reasons.length > 0 && <div><p className="rf-label">Reasons</p><ul className="rf-bullets">{d.reasons.map((r) => <li key={r.code}>{r.text}</li>)}</ul></div>}
            {d.cuts.length > 0 && <div><p className="rf-label">Stretches left out <span className="ui-caption">(times in {timezone})</span></p><ul className="rf-bullets">{d.cuts.map((c) => <li key={c.start_ms}><span className="ui-mono">{range(c.start_ms, c.end_ms, timezone)}</span>{c.text && ` · ${c.text}`}</li>)}</ul></div>}
            {d.checks.length > 0 && (
              <div>
                <p className="rf-label">Checks the reviewer relied on</p>
                <ul className="rf-bullets">
                  {d.checks.map((c) => (
                    <li key={c.id}>
                      <strong>{c.title}</strong>
                      <p>{c.explanation}</p>
                      {!!c.evidence?.length && (
                        <ul className="rf-evidence" aria-label={`What ${c.title} saw, times in ${timezone}`}>
                          {c.evidence.map((e, i) => <li key={i}>{e.text}<span className="rf-when">{when(e, timezone)}</span></li>)}
                        </ul>
                      )}
                      <p className="ui-caption">Usual harmless reason: {c.honest}</p>
                    </li>
                  ))}
                </ul>
                <p className="ui-caption">Times are in {timezone}.</p>
              </div>
            )}
          </div>
        </details>
      )}
      {until && <p className="ui-caption">To ask for another look, write to {program} by {date(until, timezone)}.</p>}
    </li>
  );
}
