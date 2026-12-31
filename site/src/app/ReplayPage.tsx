// One day played back: counted time by project and kind of work, as far as the chosen moment. Only for its owner.
import { useEffect, useState } from "react";
import { Gate, Shell } from "./Shell";
import { dashboardHref, useLoad, useLocation } from "./api";
import { countedClassDisplay, duration } from "./format";
import { PageHead, SeriesList } from "./ui/calm";
import { Button } from "./ui/Button";
import { EmptyState } from "./ui/EmptyState";
import { Widget } from "./ui/Widget";
import { atMoment, clock, type ReplayDay } from "./replay";
import { FocusHint, useWindowDays, WindowLabels } from "./WindowKinds";

const sample = (): ReplayDay => ({
  date: "2026-12-28", today: "2026-12-28", timezone: "UTC", day_s: 86_400,
  spans: [
    { start_s: 9 * 3600, end_s: 10.5 * 3600, project: "sample/game", kind: "editing" },
    { start_s: 11 * 3600, end_s: 11.6 * 3600, project: "sample/site", kind: "interaction" },
    { start_s: 14 * 3600, end_s: 15.2 * 3600, project: "sample/game", kind: "testing" },
  ],
});

/** The whole day plays in this long, whatever its length. */
const PLAY_MS = 20_000;

export default function ReplayPage() {
  const location = useLocation();
  const wanted = new URL(location, "http://parallax.local").searchParams.get("date") ?? "";
  const [date, setDate] = useState(wanted);
  const load = useLoad<ReplayDay>(`/api/app/replay${date ? `?date=${encodeURIComponent(date)}` : ""}`, sample);
  return (
    <Shell>
      <div className="grid min-w-0 gap-3">
        <PageHead title="Replay" line="Only you see this">
          A day's counted time, played back from what was already stored. Nothing on your screen is recorded.
        </PageHead>
        <a className="ui-link w-fit" href={dashboardHref(location)}>Back to Today</a>
        <Gate load={load}>
          {(day) => <>
            <label className="grid w-fit gap-1"><span className="ui-caption">Day ({day.timezone})</span>
              <input type="date" className="ui-control" value={day.date} max={day.today} onChange={event => event.target.value && setDate(event.target.value)} />
            </label>
            <Player key={day.date} day={day} />
          </>}
        </Gate>
      </div>
    </Shell>
  );
}

function Player({ day }: { day: ReplayDay }) {
  const first = day.spans[0]?.start_s ?? 0;
  const last = day.spans.reduce((end, span) => Math.max(end, span.end_s), first);
  const [at, setAt] = useState(last);
  const [playing, setPlaying] = useState(false);

  useEffect(() => {
    if (!playing) return;
    let frame = 0;
    let before: number | undefined;
    const step = (now: number) => {
      const passed = before === undefined ? 0 : now - before;
      before = now;
      setAt(at => Math.min(last, at + (passed / PLAY_MS) * (last - first)));
      frame = window.requestAnimationFrame(step);
    };
    frame = window.requestAnimationFrame(step);
    return () => window.cancelAnimationFrame(frame);
  }, [playing, first, last]);
  useEffect(() => {
    if (playing && at >= last) setPlaying(false);
  }, [playing, at, last]);
  const windows = useWindowDays(day.date, day.date);

  if (!day.spans.length) return <Widget title="Nothing to play"><EmptyState title="No counted time on this day" /></Widget>;
  const seen = atMoment(day.spans, at);
  const rows = (map: Map<string, number>, label: (key: string) => string) =>
    [...map].sort((a, b) => b[1] - a[1]).map(([key, value]) => ({ key, value, label: label(key) }));
  return <>
    <Widget title={clock(at)} meta={seen.now ? `${seen.now.project || "Unassigned"} · ${countedClassDisplay(seen.now.kind).label}` : "No counted time at this moment"} hint={`${duration(seen.total)} counted so far`}>
      <div className="flex flex-wrap items-center gap-2">
        <Button variant="primary" onClick={() => { if (!playing && at >= last) setAt(first); setPlaying(!playing); }}>{playing ? "Pause" : "Play"}</Button>
        <input type="range" className="min-w-0 flex-1" aria-label="Time of day" aria-valuetext={clock(at)} min={first} max={last} step={60} value={at}
          onChange={event => { setPlaying(false); setAt(Number(event.target.value)); }} />
      </div>
    </Widget>
    <div className="two-up">
      <Widget title="Projects"><SeriesList share empty="Nothing yet." rows={rows(seen.projects, key => key || "Unassigned")} /></Widget>
      <Widget title="Kinds of work">
        <SeriesList share empty="Nothing yet." rows={rows(seen.kinds, key => countedClassDisplay(key).label)} />
        {/* These are for the whole day, not only as far as the chosen moment. */}
        <WindowLabels days={windows} title="Over the whole day, by the window in front" />
        <FocusHint days={windows} whose="this day’s" />
      </Widget>
    </div>
  </>;
}
