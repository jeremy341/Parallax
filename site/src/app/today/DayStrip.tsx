// The day as one strip: a block for each piece of counted work, coloured by what most of it was, and striped blocks
// where an agent ran while nothing was counted for you. Under it, the same day as a list and a few counts.
// Point at or focus a block to read it; the arrow keys move between blocks.
import { useMemo, useRef, useState, type KeyboardEvent } from "react";
import { activityClock, mergePeriods, overlapPeriods, secondsIn } from "../activity";
import { duration } from "../format";
import { agentAlone, countedStretches, dayBlocks, groupInfo, mainGroup, splitParts, stripDomain, stripTicks, type Block } from "../split";
import type { Period, TodayDetail, TodaySpan } from "../types";

type Item = Period & { block?: Block }; // no block: the agent ran alone

const LIST = 5;

const groupName = (block: Block) => groupInfo(mainGroup(block.split)).label;

/** "Editing 51m, Prompting, reading 7m": what a block of mixed work was made of. */
const mix = (block: Block) => {
  const parts = splitParts(block.split).filter((p) => p.seconds >= 30).sort((a, b) => b.seconds - a.seconds);
  return parts.length > 1 ? parts.map((p) => `${p.label.toLowerCase()} ${duration(p.seconds)}`).join(" · ") : "";
};

export function DayStrip({ spans, detail, agentTotal }: { spans: TodaySpan[]; detail?: TodayDetail; agentTotal: number }) {
  const { hours, label } = useMemo(() => activityClock(detail), [detail]);
  const view = useMemo(() => {
    const agent = detail?.agent;
    const blocks: Item[] = dayBlocks(spans, hours).map((block) => ({ start_h: block.start_h, end_h: block.end_h, block }));
    const alone: Item[] = agent ? agentAlone(agent, spans, hours) : [];
    const items = [...blocks, ...alone].sort((a, b) => a.start_h - b.start_h);
    const stretches = countedStretches(spans, hours);
    const list: Item[] = [
      ...stretches.map((block) => ({ start_h: block.start_h, end_h: block.end_h, block })),
      // Very short solo runs are drawn but not listed.
      ...alone.filter((p) => p.end_h - p.start_h >= 5 / 60),
    ].sort((a, b) => b.start_h - a.start_h);
    const together = agent ? secondsIn(overlapPeriods(mergePeriods(spans, 0, hours), mergePeriods(agent, 0, hours))) : undefined;
    return { items, stretches, list, together, domain: stripDomain(items, hours) };
  }, [spans, detail, hours]);

  const { items, stretches, list, together } = view;
  const [lo, hi] = view.domain;
  const width = hi - lo;
  const buttons = useRef<(HTMLButtonElement | null)[]>([]);
  const [picked, setPicked] = useState<number | null>(null);
  const [stop, setStop] = useState(0);
  const [all, setAll] = useState(false);

  if (!items.length) return <p className="text-dim">Nothing has a time yet today.</p>;

  const shown = picked !== null ? items[picked] : undefined;
  const range = (p: Period) => `${label(p.start_h)} to ${label(p.end_h)}`;
  const tabStop = Math.min(stop, items.length - 1);

  function key(event: KeyboardEvent, i: number) {
    const next = event.key === "ArrowRight" || event.key === "ArrowDown" ? i + 1
      : event.key === "ArrowLeft" || event.key === "ArrowUp" ? i - 1
        : event.key === "Home" ? 0 : event.key === "End" ? items.length - 1 : null;
    if (next === null) return;
    event.preventDefault();
    buttons.current[Math.max(0, Math.min(items.length - 1, next))]?.focus();
  }

  const longest = stretches.reduce((most, s) => Math.max(most, s.seconds), 0);

  return (
    <div className="day">
      <div className="day-strip" role="group" aria-label="Today on one clock. Arrow keys move between blocks." data-picked={picked !== null || undefined}>
        {items.map((item, i) => (
          <button
            key={`${item.block ? "you" : "agent"}-${item.start_h}`}
            ref={(node) => { buttons.current[i] = node; }}
            type="button"
            className={`day-block${item.block ? "" : " swatch-stripe"}`}
            data-on={picked === i || undefined}
            tabIndex={i === tabStop ? 0 : -1}
            style={{
              left: `${((item.start_h - lo) / width) * 100}%`,
              width: `${((item.end_h - item.start_h) / width) * 100}%`,
              ...(item.block ? { background: groupInfo(mainGroup(item.block.split)).colour } : null),
            }}
            data-group={item.block ? mainGroup(item.block.split) : "agent"}
            aria-label={item.block ? `${groupName(item.block)}, ${range(item)}, ${duration(item.block.seconds)} counted` : `Agent alone, not counted, ${range(item)}`}
            onPointerEnter={() => setPicked(i)}
            onFocus={() => { setPicked(i); setStop(i); }}
            onClick={() => setPicked(i)}
            onKeyDown={(event) => key(event, i)}
          >
            {item.block && <span aria-hidden="true">{duration(item.block.seconds)}</span>}
          </button>
        ))}
      </div>
      <div className="day-axis" aria-hidden="true">
        {stripTicks(lo, hi).map((t) => (
          <span key={t} data-edge={t === lo ? "start" : t === hi ? "end" : undefined} style={{ left: `${((t - lo) / width) * 100}%` }}>{label(t)}</span>
        ))}
      </div>
      <p className="day-reading">
        {shown ? (
          shown.block ? (
            <><b>{groupName(shown.block)}</b> · {range(shown)} · {duration(shown.block.seconds)} counted{mix(shown.block) && ` (${mix(shown.block)})`}</>
          ) : (
            <><b>Agent alone</b> · {range(shown)} · not counted</>
          )
        ) : detail?.agent === undefined ? (
          "Agent runtime isn't reported, so only your counted time is drawn."
        ) : (
          <>Agent ran {duration(agentTotal)}. Time it ran alone is striped and not counted.</>
        )}
      </p>

      <ul className="day-list" aria-label="Stretches today, newest first">
        {(all ? list : list.slice(0, LIST)).map((item) => (
          <li key={`${item.block ? "you" : "agent"}-${item.start_h}`} data-alone={item.block ? undefined : ""}>
            <i aria-hidden="true" className={`swatch${item.block ? "" : " swatch-stripe"}`} style={item.block ? { background: groupInfo(mainGroup(item.block.split)).colour } : undefined} />
            <span className="ui-mono day-list-time">{label(item.start_h)}–{label(item.end_h)}</span>
            <span className="day-list-what">
              {item.block ? splitParts(item.block.split).filter((p) => p.seconds >= 60).sort((a, b) => b.seconds - a.seconds).slice(0, 2).map((p) => p.label).join(" · ") || groupName(item.block) : "Agent alone, not counted"}
            </span>
            <span className="ui-mono">{duration(item.block ? item.block.seconds : (item.end_h - item.start_h) * 3600)}</span>
          </li>
        ))}
      </ul>
      {list.length > LIST && (
        <button type="button" className="ui-btn ui-btn-ghost ui-btn-sm self-start" aria-expanded={all} onClick={() => setAll((v) => !v)}>
          {all ? "Show fewer" : `Show all ${list.length}`}
        </button>
      )}

      <dl className="day-counts">
        <div><dt>Stretches</dt><dd>{stretches.length}</dd></div>
        <div><dt>Longest stretch</dt><dd>{duration(longest)}</dd></div>
        <div><dt>Agent running, not added</dt><dd>{detail?.agent === undefined && agentTotal <= 0 ? "Not reported" : duration(agentTotal)}</dd></div>
        <div><dt>Counted while it ran</dt><dd>{together === undefined ? "Not reported" : duration(together)}</dd></div>
      </dl>
    </div>
  );
}
