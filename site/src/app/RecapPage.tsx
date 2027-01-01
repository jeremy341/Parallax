// A month or a year: counted time, its days or months, what it was spent on, and a picture to keep. Only for its owner.
import { useRef, useState } from "react";
import { isDemo, recapHref, useLoad, useLocation, useMe } from "./api";
import { duration, shortDate } from "./format";
import { useOwn } from "./own";
import { bars, namesForPicture, periodQuery, periodTitle, WEEKDAYS, type Hiding, type Recap } from "./recap";
import { drawPicture } from "./recap-picture";
import { sampleHiding, sampleRecap } from "./sample";
import { Gate, navigateWithinApp, Shell } from "./Shell";
import { emptySplit, groupOf, splitParts } from "./split";
import { Button, buttonClass } from "./ui/Button";
import { Facts, PageHead, SeriesList, SplitWithKey, type Fact } from "./ui/calm";
import { DayColumns } from "./ui/DayColumns";
import { Icon } from "./ui/icons";
import { Widget } from "./ui/Widget";
import WeekTabs from "./WeekTabs";

export default function RecapPage() {
  const location = useLocation();
  const params = new URL(location, "http://parallax.local").searchParams;
  const month = /^\d{4}-\d{2}$/.test(params.get("month") ?? "") ? params.get("month") : null;
  const year = /^\d{4}$/.test(params.get("year") ?? "") ? params.get("year") : null;
  const asked = year ? `year=${year}` : month ? `month=${month}` : "";
  const load = useLoad<Recap>(`/api/app/recap${asked ? `?${asked}` : ""}`, () => sampleRecap(year ? "year" : "month", year ?? month));
  // Kept so the controls stay, and keep the keyboard's place, while another period loads.
  const last = useRef<Recap>(undefined);
  if (load.state === "ready") last.current = load.data;
  const shown = last.current;
  const kind = year ? "year" : "month";
  const step = (by: number) => recapHref(periodQuery(shown!.kind, shown!.from, by), location);

  return (
    <Shell>
      <div className="grid min-w-0 gap-3">
        <WeekTabs current="recap" />
        <PageHead title={shown ? periodTitle(shown) : "Recap"} line={shown ? `${shortDate(shown.from)} to ${shortDate(shown.to)}, ${shown.to.slice(0, 4)}` : undefined}>
          Only you see this{shown ? `. Days are in ${shown.timezone} time` : ""}.
        </PageHead>
        <div className="flex flex-wrap items-center gap-2">
          <nav className="ui-segmented" aria-label="Length">
            {([["month", "Month", ""], ["year", "Year", `year=${shown ? shown.from.slice(0, 4) : new Date().getFullYear()}`]] as const).map(([id, label, query]) => (
              <a key={id} className="ui-segment" aria-current={id === kind ? "page" : undefined} href={recapHref(query, location)} onClick={navigateWithinApp}>{label}</a>
            ))}
          </nav>
          {shown && (
            <nav className="flex flex-wrap gap-2" aria-label="Other periods">
              <a className={buttonClass()} href={step(-1)} onClick={navigateWithinApp}><Icon name="left" /> Earlier</a>
              {shown.running
                ? <span className={`${buttonClass()} opacity-50`} aria-disabled="true">Later <Icon name="right" /></span>
                : <a className={buttonClass()} href={step(1)} onClick={navigateWithinApp}>Later <Icon name="right" /></a>}
            </nav>
          )}
        </div>
        <Gate load={load}>{(recap) => <View key={`${recap.kind}-${recap.from}`} recap={recap} />}</Gate>
      </div>
    </Shell>
  );
}

function View({ recap }: { recap: Recap }) {
  const noun = recap.kind;
  const split = emptySplit();
  for (const k of recap.kinds) split[groupOf(k.kind)] += k.seconds;
  const { previous, best_day } = recap;
  const change = previous && Math.floor(recap.counted_s / 60) - Math.floor(previous.counted_s / 60);
  const facts: Fact[] = [
    { label: "Active days", value: String(recap.active_days), note: "with a minute or more" },
    best_day
      ? { label: "Best day", value: shortDate(best_day.date), note: duration(best_day.counted_s) }
      : { label: "Best day", value: "None", missing: true },
    { label: "Longest streak", value: recap.longest_streak_days === 1 ? "1 day" : `${recap.longest_streak_days} days`, note: "of 15 minutes or more" },
    change === null
      ? { label: `Against the ${noun} before`, value: "Nothing to compare", missing: true }
      : {
        label: `Against the ${noun} before`,
        value: change === 0 ? "The same" : `${duration(Math.abs(change) * 60)} ${change > 0 ? "more" : "less"}`,
        note: recap.running ? `${shortDate(previous!.from)} to ${shortDate(previous!.to)}, as many days` : `${duration(previous!.counted_s)} then`,
      },
  ];
  const columns = bars(recap).map((b) => ({ ...b, agent_s: 0 }));

  return (
    <>
      {recap.running && <p className="ui-caption" role="status">This {noun} is not over yet.</p>}
      <section className="hero-card" aria-label={periodTitle(recap)}>
        <div className="hero-main">
          <p className="hero-label">{recap.running ? `Counted this ${noun}, so far` : `Counted that ${noun}`}</p>
          <p className="hero-total">{duration(recap.counted_s)}</p>
          {recap.counted_s > 0
            ? <SplitWithKey label="Counted time by activity" parts={splitParts(split)} />
            : <p className="ui-caption">No counted time in this {noun}.</p>}
        </div>
        <Facts items={facts} />
      </section>
      {recap.counted_s > 0 && (
        <>
          <Widget title={noun === "year" ? "By month" : "By day"}>
            <DayColumns columns={columns} label={noun === "year" ? "Counted time by month" : "Counted time by day"} agent={false} />
          </Widget>
          <div className="two-up">
            <Widget title="Projects" meta={`${recap.project_count} in all, ${recap.new_projects} new this ${noun}. The top five.`}>
              <SeriesList rows={recap.projects.map((p) => ({ key: p.project, label: p.project, value: p.counted_s }))} empty="No project was named." />
            </Widget>
            <Widget title="Languages" meta="As editor plugins reported them.">
              <SeriesList rows={recap.languages.map((l) => ({ key: l.name, label: l.name, value: l.seconds, language: l.name }))} empty="No editor plugin reported a language." />
            </Widget>
          </div>
          <div className="two-up">
            <Widget title="AI tools" meta="By prompts sent.">
              <SeriesList rows={recap.ai_tools.map((t) => ({ key: t.id, label: t.name, value: t.prompts, text: t.prompts.toLocaleString("en-US") }))} empty="No prompts were reported." />
            </Widget>
            <Widget title="Rhythm" className="facts-row">
              <Facts
                items={[
                  recap.busiest_weekday
                    ? { label: "Busiest weekday", value: WEEKDAYS[recap.busiest_weekday.weekday - 1], note: duration(recap.busiest_weekday.counted_s) }
                    : { label: "Busiest weekday", value: "None", missing: true },
                  recap.busiest_hour
                    ? { label: "Busiest hour", value: `${String(recap.busiest_hour.hour).padStart(2, "0")}:00`, note: duration(recap.busiest_hour.counted_s) }
                    : { label: "Busiest hour", value: "None", missing: true },
                  { label: "Prompts", value: recap.prompts.toLocaleString("en-US") },
                  { label: "Commits", value: recap.commits.toLocaleString("en-US") },
                ]}
              />
            </Widget>
          </div>
          <SavePicture recap={recap} />
        </>
      )}
    </>
  );
}

function SavePicture({ recap }: { recap: Recap }) {
  const me = useMe();
  const { data: hiding, failed } = useOwn<Hiding>("/api/app/settings", sampleHiding);
  const [withNames, setWithNames] = useState(false);
  const [note, setNote] = useState("");
  const [busy, setBusy] = useState(false);
  const allowed = namesForPicture(recap.projects, hiding);
  const username = me.state === "ready" ? me.data.user?.username : undefined;

  async function save() {
    if (!username) return;
    setBusy(true);
    setNote("");
    try {
      const blob = await drawPicture(recap, username, withNames ? allowed : []);
      const link = document.createElement("a");
      link.href = URL.createObjectURL(blob);
      link.download = `parallax-${recap.from.slice(0, recap.kind === "year" ? 4 : 7)}.png`;
      link.click();
      window.setTimeout(() => URL.revokeObjectURL(link.href), 10_000);
      setNote("Picture saved to your downloads.");
    } catch (error) {
      setNote(error instanceof Error ? error.message : "Couldn't make the picture.");
    } finally {
      setBusy(false);
    }
  }

  return (
    <Widget title="Save picture" meta="A PNG made in your browser, with your username, the times above and your languages. Nothing is uploaded.">
      <label className="flex min-h-8 items-center gap-2">
        <input type="checkbox" checked={withNames && allowed.length > 0} disabled={allowed.length === 0} onChange={(e) => setWithNames(e.target.checked)} />
        Include project names
      </label>
      <p className="ui-caption mb-2">
        {failed ? "Couldn't check which projects are hidden, so names are left off."
          : hiding?.profile.hide_projects ? "You hide your projects from others, so names are left off."
          : withNames && allowed.length ? `On the picture: ${allowed.map((p) => p.project).join(", ")}.`
          : "Hidden projects are never included."}
      </p>
      <Button variant="primary" disabled={busy || !username || (!hiding && !failed && !isDemo())} onClick={() => void save()}>Save picture</Button>
      <p className="ui-caption mt-2" role="status">{note}</p>
    </Widget>
  );
}
