// Decisions per day, stacked by outcome, with the same figures as a table.
import { dayLabel } from "@/lib/desk/time";
import { count } from "@/lib/format";
import { OUTCOME } from "@/lib/status";
import { barTotal, scaleTop, type Bar } from "@/lib/stats";
import { Table } from "../ui";

const KINDS = ["approved", "changes", "rejected"] as const;
const when = (b: Bar) => (b.from === b.to ? dayLabel(b.from) : `${dayLabel(b.from)} to ${dayLabel(b.to)}`);

export function DecisionsChart({ bars }: { bars: Bar[] }) {
  const top = scaleTop(bars);
  const slot = 100 / bars.length;
  const summary = `${count(bars.reduce((n, b) => n + barTotal(b), 0))} decisions from ${dayLabel(bars[0].from)} to ${dayLabel(bars.at(-1)!.to)}`;
  return (
    <div className="flex flex-col gap-3">
      <p className="rv-legend">{KINDS.map((k) => <span key={k}><i data-outcome={k} />{OUTCOME[k][0]}</span>)}</p>
      <div className="rv-chart">
        <div className="rv-scale" aria-hidden><span>{top}</span><span>{top / 2}</span><span>0</span></div>
        <svg role="img" aria-label={`${summary}. The table below has the figures.`}>
          <line x1="0" x2="100%" y1="50%" y2="50%" stroke="var(--line)" />
          {bars.map((bar, i) => {
            let used = 0;
            return (
              <g key={bar.to}>
                <title>{`${when(bar)}: ${KINDS.map((k) => `${bar[k]} ${OUTCOME[k][0].toLowerCase()}`).join(", ")}`}</title>
                <rect x={`${i * slot}%`} width={`${slot}%`} y="0" height="100%" fill="transparent" />
                {KINDS.map((k) => {
                  if (!bar[k]) return null;
                  used += bar[k];
                  // The outline in the card's colour keeps the parts apart.
                  return <rect key={k} data-outcome={k} x={`${(i + 0.18) * slot}%`} width={`${slot * 0.64}%`} y={`${100 - (used / top) * 100}%`} height={`${(bar[k] / top) * 100}%`} rx="3" stroke="var(--surface)" strokeWidth="1.5" />;
                })}
              </g>
            );
          })}
        </svg>
        <div className="rv-days" aria-hidden><span>{dayLabel(bars[0].from)}</span><span>{dayLabel(bars.at(-1)!.to)}</span></div>
      </div>
      <details>
        <summary className="hc-link cursor-pointer">Show as a table</summary>
        <Table headers={["Day", ...KINDS.map((k) => OUTCOME[k][0])]}>
          {bars.filter((b) => barTotal(b) > 0).reverse().map((b) => (
            <tr key={b.to}><td className="whitespace-nowrap">{when(b)}</td><td>{b.approved}</td><td>{b.changes}</td><td>{b.rejected}</td></tr>
          ))}
        </Table>
        <p className="hc-muted text-sm">Days without a decision are left out.</p>
      </details>
    </div>
  );
}
