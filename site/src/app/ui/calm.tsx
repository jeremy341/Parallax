// The parts every page is built from: the page heading, the split bar with its key, rows of name and split, and
// lists of one measure. Styles are in app-ui.css; the desktop app has the same set (site/DESIGN.md).
import { useState, type CSSProperties, type ReactNode } from "react";
import { duration } from "../format";
import { languageColour } from "../language-colours";
import { GROUPS, splitParts, type Split } from "../split";

export function PageHead({ title, line, children, actions }: { title: ReactNode; line?: ReactNode; children?: ReactNode; actions?: ReactNode }) {
  return (
    <header className="page-head">
      <div className="min-w-0">
        {line && <p className="page-head-line">{line}</p>}
        <h1 className="ui-page-title">{title}</h1>
        {children && <p className="page-head-note">{children}</p>}
      </div>
      {actions}
    </header>
  );
}

export interface Part {
  id: string;
  label: string;
  seconds: number;
  colour: string;
  /** Said when the part is pointed at or focused. */
  note?: string;
}

export function SplitBar({ parts, picked, className = "" }: { parts: readonly Part[]; picked?: string | null; className?: string }) {
  return (
    <span className={`split-bar ${className}`} data-picked={picked ? "" : undefined} aria-hidden="true">
      {parts.filter((p) => p.seconds > 0).map((p) => (
        <i key={p.id} data-on={picked === p.id ? "" : undefined} style={{ flexGrow: p.seconds, background: p.colour }} />
      ))}
    </span>
  );
}

/** The bar and its key. Pointing at or focusing a part of the key lights the same part of the bar. */
export function SplitWithKey({ parts, label }: { parts: readonly Part[]; label: string }) {
  const [picked, setPicked] = useState<string | null>(null);
  const note = parts.find((p) => p.id === picked)?.note;
  const notes = parts.some((p) => p.note);
  return (
    <div onPointerLeave={() => setPicked(null)}>
      <SplitBar parts={parts} picked={picked} />
      <ul className="split-key" aria-label={label}>
        {parts.map((p) => (
          <li key={p.id}>
            <button type="button" onPointerEnter={() => setPicked(p.id)} onFocus={() => setPicked(p.id)} onBlur={() => setPicked(null)} onClick={() => setPicked(p.id)}>
              <b>{duration(p.seconds)}</b>
              <span>
                <i aria-hidden="true" className="swatch" style={{ background: p.colour }} />
                {p.label}
              </span>
              {p.note && <span className="sr-only">. {p.note}</span>}
            </button>
          </li>
        ))}
      </ul>
      {notes && <p className="split-detail ui-caption" aria-hidden="true">{note ?? ""}</p>}
    </div>
  );
}

export interface SplitRow {
  key: string;
  name: ReactNode;
  seconds: number;
  /** Left out when the split is not known: the bar is then one neutral piece. */
  split?: Split;
}

const rowParts = (row: SplitRow): Part[] =>
  row.split ? splitParts(row.split) : [{ id: "total", label: "Counted", seconds: row.seconds, colour: "var(--series)" }];

const describe = (row: SplitRow) =>
  row.split
    ? splitParts(row.split).filter((p) => p.seconds > 0).map((p) => `${p.label} ${duration(p.seconds)}`).join(", ")
    : "split not reported";

/** Name, split bar, time. The bars share one scale: the longest row fills the width. */
export function SplitRows({ rows, label }: { rows: readonly SplitRow[]; label: string }) {
  const most = Math.max(...rows.map((r) => r.seconds), 1);
  return (
    <ul className="rows" aria-label={label}>
      {rows.map((row) => (
        <li key={row.key} title={describe(row)}>
          <span className="rows-name">{row.name}</span>
          <span className="min-w-0">
            <span className="block" style={{ width: `${Math.max(1, (row.seconds / most) * 100)}%` }}>
              <SplitBar parts={rowParts(row)} />
            </span>
            <span className="sr-only">{describe(row)}</span>
          </span>
          <span className="rows-time">{duration(row.seconds)}</span>
        </li>
      ))}
    </ul>
  );
}

/** The key alone, above rows: the four named parts, and "Other" when a row has some. */
export function GroupKey({ rows }: { rows: readonly { split?: Split }[] }) {
  const other = rows.some((r) => (r.split?.other ?? 0) > 0);
  return (
    <p className="chart-key">
      {GROUPS.filter((g) => g.id !== "other" || other).map((g) => (
        <span key={g.id}><i aria-hidden="true" className="swatch" style={{ background: g.colour }} />{g.label}</span>
      ))}
    </p>
  );
}

export interface SeriesRow {
  key: string;
  label: ReactNode;
  value: number;
  text?: string; // defaults to the value as a duration
  note?: string;
  striped?: boolean; // agent runtime
  language?: string; // draws the bar in the colour the language is known by
}

/** A ranked list of one measure, in neutral grey: colour is kept for the split and for languages. */
export function SeriesList({ rows, empty, share = false }: { rows: readonly SeriesRow[]; empty: string; share?: boolean }) {
  if (!rows.length) return <p className="text-dim">{empty}</p>;
  const most = Math.max(...rows.map((r) => r.value), 1);
  const total = rows.reduce((sum, r) => sum + r.value, 0) || 1;
  return (
    <ul className="series">
      {rows.map((r) => {
        const percent = (r.value / total) * 100;
        const colour = r.language ? languageColour(r.language) : undefined;
        return (
          <li key={r.key}>
            <span className="series-name">
              {r.label}
              {r.note && <small>{r.note}</small>}
            </span>
            <span className="series-track" aria-hidden="true"><i data-stripe={r.striped ? "" : undefined} data-language={colour ? "" : undefined} style={{ width: `${(r.value / most) * 100}%`, ...(colour && { "--language-light": colour.light, "--language-dark": colour.dark }) } as CSSProperties} /></span>
            <span className="series-value">
              {r.text ?? duration(r.value)}
              {share && <span className="sr-only">, {percent < 1 && percent > 0 ? "under 1" : Math.round(percent)} percent</span>}
            </span>
          </li>
        );
      })}
    </ul>
  );
}

export interface Fact {
  label: string;
  value: ReactNode;
  note?: ReactNode;
  striped?: boolean;
  missing?: boolean;
}

export function Facts({ items }: { items: readonly Fact[] }) {
  return (
    <dl className="facts">
      {items.map((f) => (
        <div key={f.label}>
          <dt>{f.striped && <i aria-hidden="true" className="swatch swatch-stripe" />}{f.label}</dt>
          <dd data-missing={f.missing ? "" : undefined}>{f.value}</dd>
          {f.note && <dd className="fact-note">{f.note}</dd>}
        </div>
      ))}
    </dl>
  );
}
