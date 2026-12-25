import { useId, useState } from "react";
import { duration } from "./format";
import { type CreditBreakdown } from "./activity";
import { Widget } from "./ui/Widget";
import "./counted-today.css";

const secondsLabel = (raw: number) => {
  const seconds = Math.round(raw);
  if (!seconds) return "Under 1s";
  if (seconds < 60) return `${seconds}s`;
  return seconds % 60 ? `${duration(seconds)} ${seconds % 60}s` : duration(seconds);
};

export function CountedToday({ daily, breakdown }: { daily: number; breakdown: CreditBreakdown }) {
  const uid = useId();
  const { rows, seconds, overlaps } = breakdown;
  const [pressed, setPressed] = useState<string | null>(null);
  const [focus, setFocus] = useState<string | null>(null);
  const [hover, setHover] = useState<string | null>(null);
  const selected = rows.find((row) => row.id === (hover ?? focus ?? pressed));
  const difference = daily - seconds;
  const available = rows.length > 0 && !overlaps;
  const hasEstimates = rows.some((row) => row.id === "typing" || row.id === "reading");
  const toggle = (id: string) => setPressed((active) => active === id ? null : id);
  return (
    <Widget title="Counted work time" className="counted-today-card">
      <div className="counted-today-amount" title={daily > 0 ? secondsLabel(daily) : undefined}>{duration(daily)}</div>
      {available ? (
        <div className="counted-today-breakdown">
          <div className="counted-today-bar" aria-hidden="true" onMouseLeave={() => setHover(null)}>
            {rows.map((row) => (
              <span
                key={row.id}
                data-category={row.id}
                data-highlight={selected?.id === row.id ? "yes" : selected ? "no" : undefined}
                style={{ flexBasis: `${row.seconds / seconds * 100}%`, background: row.colour }}
                onMouseEnter={() => setHover(row.id)}
                onClick={() => toggle(row.id)}
              />
            ))}
          </div>
          <ul className="counted-today-legend" aria-label="Counted time by activity" onMouseLeave={() => setHover(null)}>
            {rows.map((row) => (
              <li key={row.id}>
                <button
                  type="button"
                  aria-pressed={pressed === row.id}
                  aria-describedby={`${uid}-${row.id}`}
                  data-highlight={selected?.id === row.id ? "yes" : undefined}
                  onFocus={() => setFocus(row.id)}
                  onBlur={() => setFocus(null)}
                  onMouseEnter={() => setHover(row.id)}
                  onClick={() => toggle(row.id)}
                  onKeyDown={(event) => { if (event.key === "Escape") { setPressed(null); setHover(null); setFocus(null); } }}
                >
                  <span className="counted-today-swatch" style={{ background: row.colour }} aria-hidden="true" />
                  <span className="counted-today-name">{row.label}</span>
                  <b className="counted-today-duration">{duration(row.seconds)}</b>
                </button>
                <span id={`${uid}-${row.id}`} className="sr-only">{secondsLabel(row.seconds)}. {row.description}</span>
              </li>
            ))}
          </ul>
          <div className="counted-today-detail ui-caption">
            {selected ? (
              <span><b>{selected.label} · {secondsLabel(selected.seconds)}</b> <span>{selected.description}</span></span>
            ) : (
              <span>{hasEstimates ? "Reading, thinking and prompt writing are estimates and are labeled separately." : "The bar shows how counted time was split."}</span>
            )}
          </div>
          {Math.abs(difference) > 1 && (
            <p className="ui-caption">
              {difference > 1 ? `Breakdown available for ${duration(seconds)} of the counted total.` : "The timed breakdown and daily total don’t match in this report."}
            </p>
          )}
        </div>
      ) : (
        <p className="ui-caption counted-today-empty">
          {overlaps ? "A reliable category split isn’t available for this report." : daily > 0 ? "The daily total is available, but timed categories aren’t reported." : "No counted activity yet today."}
        </p>
      )}
    </Widget>
  );
}

export function AgentToday({ seconds, overlap, colour }: { seconds: number; overlap?: number; colour: string }) {
  return (
    <Widget title="Agent runtime" className="counted-agent-card">
      <div className="counted-agent-metrics">
        <div>
          <p className="counted-agent-amount"><span aria-hidden="true" style={{ background: colour }} />{duration(seconds)}</p>
          <p className="ui-caption">Not added to counted time.</p>
        </div>
        <div>
          <p className="counted-agent-overlap">{overlap === undefined ? "Not reported" : duration(overlap)}</p>
          <p className="ui-caption">Counted while an agent ran. Already included in the total.</p>
        </div>
      </div>
    </Widget>
  );
}
