// A private card on Habits: the longest unbroken stretches in the range.
import { useLoad } from "./api";
import { duration, shortDate } from "./format";
import type { Focus } from "./levels";
import { sampleFocus } from "./sample";
import { Facts, SeriesList } from "./ui/calm";
import { Skeleton } from "./ui/Skeleton";
import { Widget } from "./ui/Widget";

const dated = (date: string) => `${shortDate(date)}, ${date.slice(0, 4)}`;

function Pending({ title, failed }: { title: string; failed: boolean }) {
  return (
    <Widget title={title}>
      {failed ? <p className="ui-caption" role="alert">Couldn't load this. Reload the page to try again.</p> : <><p className="sr-only" role="status">Loading</p><Skeleton className="h-24" /></>}
    </Widget>
  );
}

export function FocusStretches({ from, to }: { from: string; to: string }) {
  const load = useLoad<Focus>(`/api/app/focus?from=${from}&to=${to}`, sampleFocus);
  const title = "Longest focus stretches";
  if (load.state !== "ready") return <Pending title={title} failed={load.state !== "loading"} />;
  const { longest, over_25_min, average_over_25_min_s } = load.data;
  return (
    <Widget title={title} meta="Unbroken counted time in this range. A gap under 2 minutes does not break a stretch. The filters do not apply.">
      {longest.length === 0 ? <p className="text-dim">No counted time in this range.</p> : (
        <div className="grid gap-3">
          <Facts
            items={[
              { label: "Longer than 25 minutes", value: String(over_25_min) },
              average_over_25_min_s === null
                ? { label: "Their average", value: "None", missing: true }
                : { label: "Their average", value: duration(average_over_25_min_s) },
            ]}
          />
          <SeriesList empty="" rows={longest.map((s, i) => ({ key: `${s.date}-${i}`, label: dated(s.date), note: s.project || "No project", value: s.seconds }))} />
        </div>
      )}
    </Widget>
  );
}
