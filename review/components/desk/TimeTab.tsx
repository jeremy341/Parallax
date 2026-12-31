"use client";

// Claimed and counted time, the days, the kinds, and every stretch with "leave out" while the form is open.
import { useState } from "react";
import { FEWER, REASON_TEXT } from "@/lib/desk/rules";
import { byDay, clock, dayLabel } from "@/lib/desk/time";
import { hours } from "@/lib/format";
import { Button } from "../ui";
import { useDesk } from "./DeskState";
import { Facts } from "./parts";

export function TimeTab() {
  const { w, mode, draft, set, pending } = useDesk();
  const tz = w.person.timezone;
  const may = (mode === "decide" || mode === "appeal") && !pending;
  const days = byDay(w.stretches, (s) => s.start_ms, tz);
  // The newest days of a long record are closed at first, so the page stays short.
  const [open] = useState(() => new Set(days.slice(0, 2).map(([day]) => day)));
  const longest = Math.max(1, ...w.days.map((d) => d.secs));
  const cut = (start: number) => draft.cuts.find((c) => c.start_ms === start);
  const toggle = (start_ms: number, end_ms: number) =>
    set((d) => ({ cuts: d.cuts.some((c) => c.start_ms === start_ms) ? d.cuts.filter((c) => c.start_ms !== start_ms) : [...d.cuts, { start_ms, end_ms, reason: "" }] }));
  const reason = (start: number, code: string) => set((d) => ({ cuts: d.cuts.map((c) => (c.start_ms === start ? { ...c, reason: code } : c)) }));

  return (
    <div className="flex flex-col gap-4">
      <Facts rows={[
        ["Claimed", hours(w.claimed_secs)],
        ["Counted when sent", hours(w.counted_secs)],
        ["Counted now", w.counted_now_secs === w.counted_secs ? null : hours(w.counted_now_secs)],
        ["Uploaded late", w.written?.uploaded_late_secs ? hours(w.written.uploaded_late_secs) : null],
        ["Late, no receipt from then", w.written?.receipts_in_use && w.written.late_without_receipt_secs ? hours(w.written.late_without_receipt_secs) : null],
        ["Frozen claim still counted", w.frozen?.differs ? `${hours(w.frozen.still_counted_secs)} of ${hours(w.frozen.counted_secs)}` : null],
        ["Virtual machine", w.environment?.virtual_machines.join(", ") || null],
        ["Remote session", w.environment?.remote_sessions.join(", ") || null],
        ["With input", w.connected ? hours(w.input_secs) : null],
        ["Agent time, not counted", w.connected ? hours(w.agent_secs) : null],
        ["Dates", `${dayLabel(w.from)} to ${dayLabel(w.to)}`],
      ]} />
      {w.frozen && (
        <p className="text-sm">
          <a href={`/api/programs/${w.program.slug}/submissions/${w.id}/claim-file`} download={`claim-${w.id}.json`}>Claim as sent</a>
          <span className="hc-muted">{w.frozen.signed ? " · signed" : " · not signed"}{w.frozen.differs ? " · the numbers differ now" : ""}</span>
        </p>
      )}
      {w.kinds.length > 0 && <p className="text-sm"><span className="hc-muted">Kinds: </span>{w.kinds.map((k) => `${k.kind} ${hours(k.secs)}`).join(" · ")}</p>}
      {w.days.length > 0 && (
        <ul className="dk-days" aria-label="Counted time by day">
          {w.days.map((d) => (
            <li key={d.day}>
              <span>{dayLabel(d.day)}</span>
              <svg viewBox="0 0 100 10" preserveAspectRatio="none" aria-hidden><rect width={(d.secs / longest) * 100} height="10" rx="1" /></svg>
              <span>{hours(d.secs)}</span>
            </li>
          ))}
        </ul>
      )}
      {days.length > 0 && (
        <div className="flex flex-col gap-2">
          <h4 className="dk-label">Stretches {tz && <span className="hc-muted">in their time ({tz})</span>}</h4>
          {days.map(([day, stretches]) => {
            const out = stretches.filter((s) => cut(s.start_ms)).length;
            return (
              <details key={day} className="dk-fold" open={open.has(day) || undefined}>
                <summary>
                  <span>{dayLabel(day)}</span>
                  <span className="hc-muted">{hours(stretches.reduce((n, s) => n + (s.end_ms - s.start_ms) / 1000, 0))}{out ? ` · ${out} left out` : ""}</span>
                </summary>
                <ul>
                  {stretches.map((s) => {
                    const left = cut(s.start_ms);
                    const range = `${clock(s.start_ms, tz)} to ${clock(s.end_ms, tz)}`;
                    return (
                      <li key={s.start_ms} className="dk-stretch" data-out={left ? true : undefined}>
                        <span className="hc-mono">{range}</span>
                        <span className="dk-stretch-what">{hours((s.end_ms - s.start_ms) / 1000)} · {s.kind} · {s.project}</span>
                        {left && (
                          <select className="hc-select" aria-label={`Why leave out ${range}`} value={left.reason} disabled={!may} onChange={(e) => reason(s.start_ms, e.target.value)}>
                            <option value="">Why?</option>
                            {FEWER.map((code) => <option key={code} value={code}>{REASON_TEXT[code]}</option>)}
                          </select>
                        )}
                        {may && (
                          <Button small variant="ghost" aria-label={`${left ? "Count" : "Leave out"} ${range}`} onClick={() => toggle(s.start_ms, s.end_ms)}>
                            {left ? "Count it" : "Leave out"}
                          </Button>
                        )}
                      </li>
                    );
                  })}
                </ul>
              </details>
            );
          })}
          {w.stretches_more > 0 && <p className="hc-muted text-sm">{w.stretches_more} more stretches are not listed.</p>}
          {!may && mode === "start" && <p className="hc-muted text-sm">Start the review to leave stretches out.</p>}
        </div>
      )}
    </div>
  );
}
