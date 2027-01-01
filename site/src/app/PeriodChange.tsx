// What went up and down: each project in the range beside the period just before it, on one scale.
import { minuteChange, type Change, type Periods } from "./compare";
import { duration, shortDate } from "./format";
import { Widget } from "./ui/Widget";

const changeText = (now: number, before: number) => {
  const d = minuteChange(now, before);
  return d === 0 ? "no change" : `${d > 0 ? "+" : "−"}${duration(Math.abs(d))}`;
};

const span = (dates: string[]) => (dates.length === 1 ? shortDate(dates[0]) : `${shortDate(dates[0])} to ${shortDate(dates[dates.length - 1])}`);

export function PeriodChange({ periods, rows, more, since, today }: { periods: Periods | undefined; rows: Change[]; more: number; since: string | undefined; today: string }) {
  if (!periods) {
    return (
      <Widget title="Against the period before">
        <p className="text-dim">{since ? `No earlier period to compare: your history starts on ${shortDate(since)}.` : "No earlier period to compare yet."}</p>
      </Widget>
    );
  }
  const length = periods.current.length;
  const most = Math.max(1, ...rows.flatMap((r) => [r.now, r.before]));
  const now = span(periods.current);
  const before = span(periods.previous);
  return (
    <Widget
      title={length === 1 ? "Against the day before" : `Last ${length} days against the ${length} before`}
      meta={[
        `${now} against ${before}.`,
        periods.current.at(-1) === today && "Today isn't over.",
        periods.lastWeek && since && `Your history starts on ${shortDate(since)}, too late to compare the whole range.`,
      ].filter(Boolean).join(" ")}
    >
      {rows.length === 0 ? <p className="text-dim">Nothing was counted in either period.</p> : (
        <>
          <p className="chart-key">
            <span><i aria-hidden="true" className="swatch change-before" />{before}</span>
            <span><i aria-hidden="true" className="swatch change-now" />{now}</span>
          </p>
          <ul className="series" aria-label="Counted time per project in both periods">
            {rows.map((r) => (
              <li key={r.name}>
                <span className="series-name">{r.name || "No project"}</span>
                <span className="change-bars" aria-hidden="true">
                  <span className="series-track"><i className="change-before" style={{ width: r.before ? `${(r.before / most) * 100}%` : 0, minWidth: r.before ? undefined : 0 }} /></span>
                  <span className="series-track"><i className="change-now" style={{ width: r.now ? `${(r.now / most) * 100}%` : 0, minWidth: r.now ? undefined : 0 }} /></span>
                </span>
                <span className="series-value">
                  {changeText(r.now, r.before)}
                  <span className="sr-only">: {duration(r.before)} before, {duration(r.now)} now</span>
                </span>
              </li>
            ))}
          </ul>
          {more > 0 && <p className="ui-caption">{more} smaller {more === 1 ? "project is" : "projects are"} left out.</p>}
        </>
      )}
    </Widget>
  );
}
