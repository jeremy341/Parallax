// Under Connected apps: what a program's reviewers answered about work it sent in.
import { useState } from "react";
import { useGet } from "./programs/api";
import { statusWord } from "./programs/logic";
import { StatusChip } from "./programs/parts";
import { date, range } from "./programs/time";
import type { Decision, Status } from "./programs/types";
import { duration } from "./format";
import { Button } from "./ui/Button";
import "./programs/review.css";

interface Review {
  program: string | { slug: string; name: string };
  title: string;
  status: Status;
  claimed_secs: number;
  approved_secs: number | null;
  submitted_ms: number;
  decision: Decision | null;
  appeal: { at_ms: number; text: string; answered_ms: number | null } | null;
}

export function AppReviews({ timezone }: { timezone: string }) {
  const [load, reload] = useGet<{ reviews: Review[] }>("/api/app/apps/reviews");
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
  // A held first opinion is not told to the participant: both read as in review.
  const waiting = review.status === "waiting" || review.status === "second_look";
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
        <StatusChip status={review.status} label={review.appeal && review.appeal.answered_ms === null ? "Appeal waiting" : waiting ? "In review" : statusWord(review.status)} />
      </div>
      {d && (
        <details className="disclosure" open={open} onToggle={(e) => setOpen(e.currentTarget.open)}>
          <summary>{waiting ? "Earlier answer" : "What they said"}</summary>
          <div className="rf-stack">
            {d.message && <blockquote className="rf-quote">{d.message}</blockquote>}
            {d.reasons.length > 0 && <div><p className="rf-label">Reasons</p><ul className="rf-bullets">{d.reasons.map((r) => <li key={r.code}>{r.text}</li>)}</ul></div>}
            {d.cuts.length > 0 && <div><p className="rf-label">Stretches left out</p><ul className="rf-bullets">{d.cuts.map((c) => <li key={c.start_ms}><span className="ui-mono">{range(c.start_ms, c.end_ms, timezone)}</span>{c.text && ` · ${c.text}`}</li>)}</ul></div>}
            {d.checks.length > 0 && <div><p className="rf-label">Checks the reviewer relied on</p><ul className="rf-bullets">{d.checks.map((c) => <li key={c.id}>{c.title}. <span className="text-dim">Usual harmless reason: {c.honest}</span></li>)}</ul></div>}
          </div>
        </details>
      )}
      <p className="ui-caption">To ask for another look, write to {program}.</p>
    </li>
  );
}
