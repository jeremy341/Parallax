// One day, opened up: its stretches in order, what is in a chosen stretch, project or kind of work, and the counted
// time played back. The day and the choice are in the address. Only for its owner.
import { useEffect, useId, useRef, useState } from "react";
import { Gate, navigateWithinApp, Shell } from "./Shell";
import { dashboardHref, useLoad, useLocation, weekHref } from "./api";
import { activityClock } from "./activity";
import { fromIso, iso } from "./analytics";
import { countedClassDisplay, duration } from "./format";
import { sampleDay } from "./sample";
import { splitOf, splitParts } from "./split";
import { PageHead, SeriesList, SplitBar } from "./ui/calm";
import { Button, buttonClass } from "./ui/Button";
import { EmptyState } from "./ui/EmptyState";
import { Icon } from "./ui/icons";
import { Widget } from "./ui/Widget";
import { atMoment, languagesIn, secondsOf, stretches, type ReplayDay, type ReplaySpan, type Stretch } from "./replay";
import { FocusHint, useWindowDays, WindowLabels } from "./WindowKinds";

/** The whole day plays in this long, whatever its length. */
const PLAY_MS = 20_000;

/** What the stretches are narrowed to, if anything. */
type Choice = { project: string } | { kind: string } | null;

function choiceIn(params: URLSearchParams): Choice {
  const project = params.get("project");
  if (project !== null) return { project };
  const kind = params.get("kind");
  return kind ? { kind } : null;
}

/** Writes the address. Another day is a step back can return from; a choice within it is not. */
function show(changes: Record<string, string | null>, step = false) {
  const url = new URL(window.location.href);
  for (const [name, value] of Object.entries(changes)) {
    if (value === null) url.searchParams.delete(name);
    else url.searchParams.set(name, value);
  }
  window.history[step ? "pushState" : "replaceState"](null, "", url);
  window.dispatchEvent(new Event("parallax:navigate"));
}
const choose = (choice: Choice) =>
  show({
    project: choice && "project" in choice ? choice.project : null,
    kind: choice && "kind" in choice ? choice.kind : null,
    at: null,
  });
const goTo = (date: string) => show({ date, project: null, kind: null, at: null }, true);

const nameOf = (project: string) => project || "Unassigned";
const kindName = (kind: string) => countedClassDisplay(kind).label;
const shift = (date: string, days: number) => {
  const d = fromIso(date);
  d.setDate(d.getDate() + days);
  return iso(d);
};
const rowsOf = (map: Map<string, number>, label: (key: string) => string) =>
  [...map].sort((a, b) => b[1] - a[1]).map(([key, value]) => ({ key, value, label: label(key) }));
const sumBy = (spans: readonly ReplaySpan[], key: (span: ReplaySpan) => string) => {
  const out = new Map<string, number>();
  for (const s of spans) out.set(key(s), (out.get(key(s)) ?? 0) + s.end_s - s.start_s);
  return out;
};

export default function ReplayPage() {
  const location = useLocation();
  const params = new URL(location, "http://parallax.local").searchParams;
  const asked = params.get("date") ?? "";
  // The server says what is wrong with anything else.
  const date = /^\d{4}-\d{2}-\d{2}$/.test(asked) ? asked : "";
  const load = useLoad<ReplayDay>(`/api/app/replay${asked ? `?date=${encodeURIComponent(asked)}` : ""}`, () => sampleDay(new URLSearchParams(window.location.search)));
  // Kept so the day controls stay, and keep the keyboard's place, while another day loads.
  const last = useRef<ReplayDay>(undefined);
  if (load.state === "ready") last.current = load.data;
  const shown = date || last.current?.date;
  const today = last.current?.today;

  return (
    <Shell>
      <div className="grid min-w-0 gap-3">
        <PageHead title={shown ? fromIso(shown).toLocaleDateString("en-US", { weekday: "long", month: "long", day: "numeric", year: "numeric" }) : "Day"} line="Only you see this">
          A day's counted time, from what was already stored. Nothing on your screen is recorded.
        </PageHead>
        {shown && today && (
          <nav className="flex flex-wrap items-center gap-2" aria-label="Days">
            <Button onClick={() => goTo(shift(shown, -1))}><Icon name="left" /> Previous day</Button>
            <Button disabled={shown >= today} onClick={() => goTo(shift(shown, 1))}>Next day <Icon name="right" /></Button>
            <input type="date" className="ui-control" aria-label={`Day, ${last.current?.timezone}`} value={shown} max={today} onChange={(event) => event.target.value && goTo(event.target.value)} />
            <a className="ui-link ml-auto" href={weekHref(shown, location)} onClick={navigateWithinApp}>Its week</a>
            <a className="ui-link" href={dashboardHref(location)} onClick={navigateWithinApp}>Today</a>
          </nav>
        )}
        {/* The open stretch is named by the second it starts. */}
        <Gate load={load}>{(day) => <Day key={day.date} day={day} choice={choiceIn(params)} open={params.has("at") ? Number(params.get("at")) : undefined} />}</Gate>
      </div>
    </Shell>
  );
}

function Day({ day, choice, open }: { day: ReplayDay; choice: Choice; open: number | undefined }) {
  const first = day.spans[0]?.start_s ?? 0;
  const last = day.spans.reduce((end, span) => Math.max(end, span.end_s), first);
  const [at, setAt] = useState(last);
  const [playing, setPlaying] = useState(false);
  const inside = useRef<HTMLDivElement>(null);
  const clock = activityClock(day);
  const time = (seconds: number) => clock.label(seconds / 3600);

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

  if (!day.spans.length) {
    return (
      <Widget title="Stretches">
        {day.stored_s >= 60
          ? <EmptyState title="No times for this day" text={`${duration(day.stored_s)} was counted, but the upload has no start and end times to show.`} />
          : <EmptyState title="No counted time on this day" />}
      </Widget>
    );
  }
  const seen = atMoment(day.spans, at);
  /** A name in the lists that opens what is inside it. */
  const pick = (next: NonNullable<Choice>, label: string, on: boolean) => (
    <button type="button" className="ui-link cursor-pointer text-left" aria-pressed={on} onClick={() => {
      choose(on ? null : next);
      if (!on) inside.current?.focus();
    }}>{label}</button>
  );
  const picked = choice && "project" in choice ? choice.project : undefined;
  const pickedKind = choice && "kind" in choice ? choice.kind : undefined;

  return <>
    <Widget title={time(at)} meta={seen.now ? `${nameOf(seen.now.project)} · ${kindName(seen.now.kind)}` : "No counted time at this moment"} hint={`${duration(seen.total)} counted so far`}>
      <div className="flex flex-wrap items-center gap-2">
        <Button variant="primary" onClick={() => { if (!playing && at >= last) setAt(first); setPlaying(!playing); }}>{playing ? "Pause" : "Play"}</Button>
        <input type="range" className="min-w-0 flex-1" aria-label="Time of day" aria-valuetext={time(at)} min={first} max={last} step={60} value={at}
          onChange={event => { setPlaying(false); setAt(Number(event.target.value)); }} />
      </div>
    </Widget>
    <div className="two-up">
      <Widget title="Projects" hint="Choose one to look inside">
        <SeriesList share empty="Nothing yet." rows={[...seen.projects].sort((a, b) => b[1] - a[1]).map(([key, value]) => ({ key, value, label: pick({ project: key }, nameOf(key), picked === key) }))} />
      </Widget>
      <Widget title="Kinds of work">
        <SeriesList share empty="Nothing yet." rows={[...seen.kinds].sort((a, b) => b[1] - a[1]).map(([key, value]) => ({ key, value, label: pick({ kind: key }, kindName(key), pickedKind === key) }))} />
        {/* These are for the whole day, not only as far as the chosen moment. */}
        <WindowLabels days={windows} title="Over the whole day, by the window in front" />
        <FocusHint days={windows} whose="this day’s" />
      </Widget>
    </div>
    <div ref={inside} tabIndex={-1} role="region" aria-label="Inside the day" className="grid min-w-0 gap-3">
      <Inside day={day} choice={choice} open={open} time={time} />
    </div>
  </>;
}

/** The stretches, all of them or those of the chosen project or kind, and what is in the choice. */
function Inside({ day, choice, open, time }: { day: ReplayDay; choice: Choice; open: number | undefined; time: (seconds: number) => string }) {
  const all = stretches(day.spans);
  const project = choice && "project" in choice ? choice.project : undefined;
  const kind = choice && "kind" in choice ? choice.kind : undefined;
  const chosen = project !== undefined ? day.spans.filter((s) => s.project === project)
    : kind !== undefined ? day.spans.filter((s) => s.kind === kind)
    : undefined;
  const list = chosen ? all.filter((s) => s.spans.some((span) => chosen.includes(span))) : all;
  const title = project !== undefined ? nameOf(project) : kind !== undefined ? kindName(kind) : undefined;

  return <>
    {title !== undefined && (
      <Widget title={title} meta={project !== undefined ? "This project on this day" : "This kind of work on this day"}
        actions={<Button size="sm" variant="ghost" onClick={() => choose(null)}>Show the whole day</Button>}>
        {chosen!.length
          ? <Details day={day} spans={chosen!} time={time} project={project} tools={project !== undefined ? day.tools.filter((t) => t.project === project) : undefined} />
          : <EmptyState title="Nothing counted for this on this day" />}
      </Widget>
    )}
    <Widget title="Stretches" meta="Work on one project on one computer. A pause of more than 5 minutes starts a new one. Open one to see what is in it.">
      <ol className="stretches">
        {list.map((stretch) => (
          <StretchRow key={stretch.start_s} day={day} stretch={stretch} time={time} open={open !== undefined && Math.round(stretch.start_s) === open} />
        ))}
      </ol>
    </Widget>
    {title === undefined && (
      <Widget title="Languages and AI tools" meta="Over the whole day, as far as editor plugins and agents reported them.">
        <Reported languages={languagesIn(day.spans, day.languages)} tools={day.tools} />
      </Widget>
    )}
  </>;
}

function StretchRow({ day, stretch, time, open }: { day: ReplayDay; stretch: Stretch; time: (seconds: number) => string; open: boolean }) {
  const panel = useId();
  const row = useRef<HTMLLIElement>(null);
  // A link to a stretch brings it into view.
  useEffect(() => { if (open) row.current?.scrollIntoView({ block: "nearest" }); }, []);
  const split = splitOf(stretch.spans.map((s) => ({ kind: s.kind, seconds: s.end_s - s.start_s })));
  return (
    <li ref={row}>
      <button type="button" aria-expanded={open} aria-controls={panel} onClick={() => show({ at: open ? null : String(Math.round(stretch.start_s)) })}>
        <span className="stretch-time">{time(stretch.start_s)}–{time(stretch.end_s)}</span>
        <span className="stretch-name">{nameOf(stretch.project)}</span>
        <span className="stretch-length">{duration(stretch.seconds)}</span>
        <SplitBar parts={splitParts(split)} />
      </button>
      <div id={panel} hidden={!open}>
        {open && <>
          <Details day={day} spans={stretch.spans} time={time} />
          <p className="ui-caption mt-2">AI tool prompts and window kinds are kept for a day and a project, not for a stretch.</p>
        </>}
      </div>
    </li>
  );
}

/** What is in a set of counted spans. `tools` is left out where prompts are not known for it. */
function Details({ day, spans, time, project, tools }: { day: ReplayDay; spans: ReplaySpan[]; time: (seconds: number) => string; project?: string; tools?: ReplayDay["tools"] }) {
  // Unassigned time has no name to ask by.
  const windows = useWindowDays(project ? day.date : "", day.date, project);
  const computers = [...new Set(spans.map((s) => s.computer))].map((i) => day.computers[i] || "Unnamed computer");
  const projects = [...new Set(spans.map((s) => nameOf(s.project)))];
  return (
    <>
      <dl className="stretch-facts">
        <div><dt>{projects.length > 1 ? "Projects" : "Project"}</dt><dd>{projects.join(", ")}</dd></div>
        <div><dt>{computers.length > 1 ? "Computers" : "Computer"}</dt><dd>{computers.join(", ")}</dd></div>
        <div><dt>First start</dt><dd>{time(spans[0].start_s)}</dd></div>
        <div><dt>Last end</dt><dd>{time(spans[spans.length - 1].end_s)}</dd></div>
        <div><dt>Counted</dt><dd>{duration(secondsOf(spans))}</dd></div>
      </dl>
      <div className="two-up mt-3">
        <div>
          <p className="ui-caption">Kinds of work</p>
          <SeriesList share empty="" rows={rowsOf(sumBy(spans, (s) => s.kind), kindName)} />
        </div>
        <div><Reported languages={languagesIn(spans, day.languages)} tools={tools} /></div>
      </div>
      {project && <><WindowLabels days={windows} /><FocusHint days={windows} whose="this project’s" /></>}
    </>
  );
}

function Reported({ languages, tools }: { languages: Map<string, number>; tools?: ReplayDay["tools"] }) {
  const prompts = new Map<string, number>();
  for (const t of tools ?? []) prompts.set(t.name, (prompts.get(t.name) ?? 0) + t.prompts);
  return (
    <>
      <p className="ui-caption">Languages</p>
      <SeriesList empty="No editor plugin reported a language." rows={rowsOf(languages, (name) => name).map((r) => ({ ...r, language: r.key }))} />
      {tools && <>
        <p className="ui-caption mt-3">AI tool prompts</p>
        <SeriesList empty="No prompts reported." rows={rowsOf(prompts, (name) => name).map((r) => ({ ...r, text: String(r.value) }))} />
      </>}
    </>
  );
}
