import { useRef, useState, type ReactNode } from "react";
import { duration } from "./format";
import {
  kairosTotal, parallaxTotal, readTrackerExport, sameRange,
  type ComparisonTotal, type DateRange, type TrackerComparison, type TrackerSource,
} from "./sourceComparison";
import type { DayTotal } from "./types";
import { Button } from "./ui/Button";
import { Widget } from "./ui/Widget";

const LABELS = { kairos: "Kairos", hackatime: "Hackatime" } as const;
const formatter = new Intl.DateTimeFormat("en-US", { month: "short", day: "numeric", year: "numeric", timeZone: "UTC" });
const rangeLabel = ({ start, end }: DateRange) =>
  start === end ? formatter.format(new Date(start)) : formatter.formatRange(new Date(start), new Date(end));

function Total({ data, note }: { data: ComparisonTotal; note?: string }) {
  return (
    <div>
      <p className="text-base font-semibold tabular-nums text-ink">{duration(data.seconds)}</p>
      <p className="ui-caption">{rangeLabel(data)}{note && " · " + note}</p>
    </div>
  );
}

function SourceRow({ label, children, actions, instructions }: {
  label: string; children: ReactNode; actions?: ReactNode; instructions?: ReactNode;
}) {
  return (
    <div className="grid gap-2 border-t border-line py-3 sm:grid-cols-[minmax(7rem,1fr)_minmax(10rem,1.5fr)_10.5rem] sm:items-center sm:gap-x-4">
      <h3 className="text-sm font-semibold text-ink">{label}</h3>
      <div className="min-w-0">{children}</div>
      {actions && <div className="flex flex-wrap gap-2 sm:justify-end">{actions}</div>}
      {instructions && <div className="sm:col-span-full">{instructions}</div>}
    </div>
  );
}

function ImportRow({ source, range }: { source: TrackerSource; range: DateRange }) {
  const input = useRef<HTMLInputElement>(null);
  const [snapshot, setSnapshot] = useState<TrackerComparison>();
  const [error, setError] = useState("");
  const [reading, setReading] = useState(false);
  const label = LABELS[source];
  const total = snapshot?.source === "kairos" ? kairosTotal(snapshot, range) : snapshot?.total;
  const mismatch = total && !sameRange(total, range);
  const instructions = source === "kairos" ? (
    <>In Kairos settings, choose <strong>Download my data</strong>, then select the JSON file here.</>
  ) : (
    <>In <a className="underline underline-offset-4 hover:text-ink" href="https://hackatime.hackclub.com/my/settings/imports_exports" target="_blank" rel="noreferrer">Hackatime’s Imports &amp; Exports</a>,
      request an export{range.start === range.end ? " for " : " covering "}{rangeLabel(range)}. Unzip the emailed download and choose its JSON file here.</>
  );

  async function read(file: File) {
    setReading(true);
    setError("");
    try {
      setSnapshot(await readTrackerExport(file, source));
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : "Couldn’t read this export.");
    } finally {
      setReading(false);
    }
  }

  return (
    <SourceRow
      label={label}
      actions={
        <>
          <input
            ref={input}
            type="file"
            accept=".json,application/json"
            aria-label={label + " JSON export"}
            hidden
            onChange={(event) => {
              const file = event.currentTarget.files?.[0];
              event.currentTarget.value = "";
              if (file) void read(file);
            }}
          />
          <Button aria-label={(snapshot ? "Replace file" : "Choose file") + ": " + label + " export"} onClick={() => input.current?.click()} disabled={reading}>
            {snapshot ? "Replace file" : "Choose file"}
          </Button>
          {snapshot && (
            <Button variant="ghost" aria-label={"Clear " + label + " comparison"} disabled={reading} onClick={() => {
              setSnapshot(undefined);
              setError("");
            }}>Clear</Button>
          )}
        </>
      }
      instructions={
        <>
          {!snapshot && <p className="ui-caption max-w-[65ch]">{instructions}</p>}
          {error && <p className="mt-1 text-sm text-ink" role="alert">{error}</p>}
        </>
      }
    >
      <div aria-live="polite">
        {reading ? <p className="ui-caption">Reading locally…</p> :
          total ? <Total data={total} note={mismatch ? "Different date range" : undefined} /> :
            <p className="ui-caption">{snapshot ? "This export ends before the selected range." : "No export loaded"}</p>}
      </div>
    </SourceRow>
  );
}

export default function SourcesComparison({ daily, dates }: { daily: DayTotal[]; dates: string[] }) {
  if (!dates.length) return null;
  const range = { start: dates[0], end: dates[dates.length - 1] };
  const total = parallaxTotal(daily, dates);

  return (
    <Widget title="Compare trackers" meta={<>Separate totals for {rangeLabel(range)}. Project and tool filters don’t apply here.</>}>
      <SourceRow label="Parallax">
        {total ? <Total data={total} note="Counted time" /> : <p className="ui-caption">No Parallax daily totals for the full selected range.</p>}
      </SourceRow>
      <ImportRow source="kairos" range={range} />
      <ImportRow source="hackatime" range={range} />
      <p className="ui-caption border-t border-line pt-3">
        Files are read on this device. Results clear when you leave this view. The same work can appear in different trackers,
        so imported time never changes your Parallax totals, streak, or leaderboard.
      </p>
    </Widget>
  );
}
