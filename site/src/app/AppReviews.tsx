// Under Connected apps: what a program's reviewers answered about work it sent in.
import { useEffect, useState } from "react";
import { duration } from "./format";
import { withRequestTimeout } from "./request-timeout";
import { banLine, banNote, date, range, reviewState, statusWord, when, type ReviewState } from "./review-state";
import { Button } from "./ui/Button";
import "./app-reviews.css";

interface Review extends ReviewState {
  program: string | { slug: string; name: string };
  title: string;
  claimed_secs: number;
  approved_secs: number | null;
  submitted_ms: number;
  decision: {
    message: string;
    reasons: { code: string; text: string }[];
    cuts: { start_ms: number; end_ms: number; text?: string }[];
    checks: { id: string; title: string; explanation: string; honest: string; evidence?: { text: string; day: string | null; start_ms: number | null; end_ms: number | null }[] }[];
  } | null;
  appeal: { at_ms: number; text: string; answered_ms: number | null } | null;
  ban?: { message: string; until_ms: number | null } | null;
}

export function AppReviews({ timezone, removed = 0 }: { timezone: string; removed?: number }) {
  // null while loading; empty when there is nothing to show, signed out included.
  const [reviews, setReviews] = useState<Review[] | null>(null);
  const [failed, setFailed] = useState(false);
  const [revision, setRevision] = useState(0);
  // Removing a program changes what its reviews say.
  useEffect(() => {
    const controller = new AbortController();
    void withRequestTimeout(async signal => {
      const response = await fetch("/api/app/apps/reviews", { credentials: "same-origin", cache: "no-store", redirect: "error", headers: { Accept: "application/json" }, signal });
      if (response.status === 401 || response.status === 404) return [];
      if (!response.ok) throw new Error();
      return (await response.json() as { reviews: Review[] }).reviews;
    }, 20_000, "timeout", controller.signal).then(
      list => { if (!controller.signal.aborted) { setReviews(list); setFailed(false); } },
      () => { if (!controller.signal.aborted) setFailed(true); },
    );
    return () => controller.abort();
  }, [revision, removed]);
  if (failed) {
    return <div className="grid justify-items-start gap-2" role="alert"><p className="ui-caption">Couldn't load your reviews.</p><Button onClick={() => setRevision(n => n + 1)}>Try again</Button></div>;
  }
  if (!reviews?.length) return null;
  return (
    <section aria-labelledby="app-reviews-title" className="mt-3 border-t border-line pt-4">
      <h3 id="app-reviews-title" className="ui-widget-title">Reviews</h3>
      <ul className="settings-list">
        {reviews.map((review) => <Item key={`${review.submitted_ms}-${review.title}`} review={review} timezone={timezone} />)}
      </ul>
    </section>
  );
}

function Item({ review, timezone }: { review: Review; timezone: string }) {
  const [open, setOpen] = useState(false);
  const program = typeof review.program === "string" ? review.program : review.program.name;
  const d = review.decision;
  const { undecided, label, until } = reviewState(review);
  const banned = banNote(program, review);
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
        <span className="rf-chip" data-status={review.status}>{label ?? statusWord(review.status)}</span>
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
      {banned?.message && <blockquote className="rf-quote">{banned.message}</blockquote>}
      {review.ban && <p className="ui-caption">{banLine(program, review.ban, timezone)} {banned?.ask}</p>}
      {until && <p className="ui-caption">To ask for another look, write to {program} by {date(until, timezone)}.</p>}
    </li>
  );
}
