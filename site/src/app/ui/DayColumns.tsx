// One column per day (or week): the counted parts stacked, and agent runtime striped beside them on the same scale.
// The two are never added. Point at a column, or focus one and use the arrow keys, to read it.
import { useRef, useState, type KeyboardEvent } from "react";
import { weekStart } from "../analytics";
import { duration, shortDate } from "../format";
import { emptySplit, GROUPS, groupOf, splitParts, type Split } from "../split";
import type { DayTotal, Entry } from "../types";

export interface Column {
  key: string;
  label: string;
  counted_s: number;
  agent_s: number;
  /** Left out when the parts are not known: the column is then one neutral piece. */
  split?: Split;
}

/** Days, or Monday-start weeks named by their first date. With history entries each column also gets its split. */
export function columnsOf(days: DayTotal[], entries?: Entry[], weekly = false): Column[] {
  const splits = new Map<string, Split>();
  for (const e of entries ?? []) {
    const key = weekly ? weekStart(e.date) : e.date;
    let split = splits.get(key);
    if (!split) splits.set(key, (split = emptySplit()));
    split[groupOf(e.kind)] += e.counted_s;
  }
  const out = new Map<string, Column>();
  for (const d of days) {
    const key = weekly ? weekStart(d.date) : d.date;
    const column = out.get(key);
    if (column) {
      column.counted_s += d.counted_s;
      column.agent_s += d.agent_s;
    } else {
      out.set(key, { key, label: shortDate(d.date), counted_s: d.counted_s, agent_s: d.agent_s, split: splits.get(key) });
    }
  }
  return [...out.values()];
}

const describe = (c: Column, agent: boolean) => {
  const parts = c.split ? splitParts(c.split).filter((p) => p.seconds >= 60).map((p) => `${p.label.toLowerCase()} ${duration(p.seconds)}`) : [];
  return `${duration(c.counted_s)} counted${parts.length ? ` (${parts.join(", ")})` : ""}${agent ? `, agent ran ${duration(c.agent_s)}` : ""}`;
};

/** `agent` false: agent runtime is not known per column, so it is neither drawn nor named. `onSelect` makes a column
    a choice, for a list below that follows it. */
export function DayColumns({ columns, label, weekly = false, agent = true, selected, onSelect }: { columns: Column[]; label: string; weekly?: boolean; agent?: boolean; selected?: string; onSelect?: (key: string) => void }) {
  const [picked, setPicked] = useState<number | null>(null);
  const [stop, setStop] = useState(columns.length - 1);
  const items = useRef<(HTMLButtonElement | null)[]>([]);
  if (columns.every((c) => c.counted_s <= 0 && c.agent_s <= 0)) {
    return <p className="text-dim">Nothing in these {columns.length} {weekly ? "weeks" : "days"}.</p>;
  }
  const most = Math.max(...columns.map((c) => Math.max(c.counted_s, c.agent_s)), 1);
  const height = (seconds: number) => `${(seconds / most) * 100}%`;
  const at = picked !== null && picked < columns.length ? columns[picked] : undefined;
  const tabStop = Math.max(0, Math.min(stop, columns.length - 1));
  const anySplit = columns.some((c) => c.split);
  // The key names what the columns hold, "Other" (older rules' kinds) included.
  const all = emptySplit();
  for (const c of columns) if (c.split) for (const g of GROUPS) all[g.id] += c.split[g.id];

  function key(event: KeyboardEvent, i: number) {
    const next = event.key === "ArrowRight" ? i + 1 : event.key === "ArrowLeft" ? i - 1
      : event.key === "Home" ? 0 : event.key === "End" ? columns.length - 1 : null;
    if (next === null) return;
    event.preventDefault();
    items.current[Math.max(0, Math.min(columns.length - 1, next))]?.focus();
  }

  return (
    <div onPointerLeave={() => setPicked(null)}>
      <p className="chart-key">
        {anySplit ? (
          splitParts(all).map((p) => <span key={p.id}><i aria-hidden="true" className="swatch" style={{ background: p.colour }} />{p.label}</span>)
        ) : (
          <span><i aria-hidden="true" className="swatch" style={{ background: "var(--counted)" }} />Counted</span>
        )}
        {agent && <span><i aria-hidden="true" className="swatch swatch-stripe" />Agent runtime, not added</span>}
      </p>
      <ul className="columns" data-many={columns.length > 31 || undefined} aria-label={`${label}. Arrow keys move between columns.`}>
        {columns.map((c, i) => (
          <li key={c.key}>
            <button
              ref={(node) => { items.current[i] = node; }}
              type="button"
              className="column"
              data-on={picked === i || (picked === null && selected === c.key) || undefined}
              aria-pressed={onSelect ? selected === c.key : undefined}
              tabIndex={i === tabStop ? 0 : -1}
              aria-label={`${weekly ? "Week from " : ""}${c.label}: ${describe(c, agent)}`}
              onPointerEnter={() => setPicked(i)}
              onFocus={() => { setPicked(i); setStop(i); }}
              onBlur={() => setPicked(null)}
              onClick={() => { setPicked(i); onSelect?.(c.key); }}
              onKeyDown={(event) => key(event, i)}
            >
              <span className="column-stack" aria-hidden="true">
                {c.split ? (
                  splitParts(c.split).filter((p) => p.seconds > 0).map((p) => <i key={p.id} style={{ height: height(p.seconds), background: p.colour }} />)
                ) : (
                  c.counted_s > 0 && <i style={{ height: height(c.counted_s), background: "var(--counted)" }} />
                )}
              </span>
              {agent && <span className="flex h-full w-[30%] max-w-2 items-end" aria-hidden="true">
                <span className="column-agent !w-full" style={{ height: height(c.agent_s) }} />
              </span>}
            </button>
          </li>
        ))}
      </ul>
      <div className="columns-axis" aria-hidden="true">
        <span>{columns[0].label}</span>
        {columns.length > 6 && <span>{columns[Math.floor(columns.length / 2)].label}</span>}
        <span>{columns[columns.length - 1].label}</span>
      </div>
      <p className="columns-reading">
        {at ? (
          <><b>{weekly ? `Week from ${at.label}` : at.label}</b> · {describe(at, agent)}</>
        ) : (
          <>Point at a column to read it.</>
        )}
      </p>
    </div>
  );
}
