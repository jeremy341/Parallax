// Languages and tools: where counted time went, by language, editor, system and kind of counted time.
// Every share here is of counted time only. Agent runtime is never added to a slice.
import { PieCenter } from "@/components/charts/pie-center";
import type { PieData } from "@/components/charts/pie-context";
import { PieChart } from "@/components/charts/pie-chart";
import { PieSlice } from "@/components/charts/pie-slice";
import type { ViewProps } from "./AnalyticsFrame";
import { brandColour, type BrandKind } from "./brand";
import { colourMap, MAX_SLICES, OTHER_COLOUR, totalsBy, type Total } from "./analytics";
import { CLASSES, COLOURS, duration, osName } from "./format";
import { BarList } from "./parts";
import type { ClassId } from "./types";
import { EmptyState } from "./ui/EmptyState";
import { StatTile } from "./ui/StatTile";
import { Widget } from "./ui/Widget";

const TOP = 5; // with more than six names, the largest five get a slice of their own and the rest are "Other"
const SIZE = 220; // px, fixed so the chart fits a 360px screen
const HOLE = 70; // px, inner radius of the donut

const unnamed = (name: string) => (name === "" ? "Not reported" : name);
const systemName = (os: string) => (os === "" ? "Not reported" : osName(os));
const kindName = (id: string) => CLASSES[id as ClassId]?.label ?? id;

function percentText(p: number): string {
  if (p <= 0) return "0%";
  if (p < 1) return "<1%";
  return `${Math.round(p)}%`;
}

interface Slice {
  label: string;
  seconds: number;
  percent: number;
  color: string;
}

/** Counted slices only: the largest five, then "Other". Zero-counted names are left out. */
function slicesOf(totals: Total[], label: (name: string) => string, order: string[], brand?: BrandKind): { slices: Slice[]; total: number } {
  const counted = totals.filter((t) => t.counted_s > 0);
  const total = counted.reduce((sum, t) => sum + t.counted_s, 0);
  const own = counted.length > MAX_SLICES ? TOP : counted.length;
  const colours = colourMap(counted.slice(0, own).map((t) => t.name), order);
  const shown = counted.slice(0, own).map((t) => ({ label: label(t.name), seconds: t.counted_s, color: (brand && brandColour(brand, t.name)) || colours.get(t.name)! }));
  const rest = counted.slice(own).reduce((sum, t) => sum + t.counted_s, 0);
  if (rest > 0) shown.push({ label: "Other", seconds: rest, color: OTHER_COLOUR });
  const slices = shown.map((s) => ({ ...s, percent: (s.seconds / total) * 100 }));
  return { slices, total };
}

/** The name with the most counted time. A blank name means not reported, so it can't be the top one. */
function TopTile({ title, totals, label, brand }: { title: string; totals: Total[]; label: (name: string) => string; brand?: BrandKind }) {
  const top = totals.find((t) => t.name !== "" && t.counted_s > 0);
  return (
    <StatTile
      label={title}
      value={top ? label(top.name) : "None"}
      colour={(brand && top && brandColour(brand, top.name)) || COLOURS.counted}
      note={top ? `${duration(top.counted_s)} counted` : "None reported with counted time"}
    />
  );
}

/** One panel: a donut of counted time with a legend. Hover shows the name, time and percent in the centre. */
function SharePanel({ title, totals, label, order, brand }: { title: string; totals: Total[]; label: (name: string) => string; order: string[]; brand?: BrandKind }) {
  const { slices, total } = slicesOf(totals, label, order, brand);
  if (total === 0) {
    return (
      <Widget title={title}>
        <EmptyState title="Nothing in this range" text="No counted time matches this range and these filters." />
      </Widget>
    );
  }
  // The chart is not mounted for zero data: Bklit logs errors on all-zero slices.
  const data: PieData[] = slices.map((s) => ({ label: s.label, value: s.seconds, color: s.color }));
  return (
    <Widget title={title}>
      <div className="flex flex-wrap items-center gap-6">
        <div
          className="flex-none"
          role="img"
          aria-label={`${title} share of counted time: ${slices.map((s) => `${s.label}, ${duration(s.seconds)}, ${percentText(s.percent)}`).join("; ")}.`}
        >
          <PieChart size={SIZE} innerRadius={HOLE} data={data} padAngle={0.025}>
            {data.map((_, i) => (
              <PieSlice key={i} index={i} />
            ))}
            <PieCenter>
              {({ isHovered, data: hovered }) =>
                isHovered ? (
                  <div className="grid max-w-[116px] justify-items-center gap-0.5 text-center">
                    <p className="line-clamp-2 text-[13px] leading-tight font-semibold">{hovered.label}</p>
                    <p className="text-[18px] font-semibold tabular-nums">{duration(hovered.value)}</p>
                    <p className="text-[13px] text-dim tabular-nums">{percentText((hovered.value / total) * 100)}</p>
                  </div>
                ) : (
                  <div className="grid justify-items-center gap-0.5 text-center">
                    <p className="text-[13px] text-dim">Total</p>
                    <p className="text-[18px] font-semibold tabular-nums">{duration(total)}</p>
                  </div>
                )
              }
            </PieCenter>
          </PieChart>
        </div>
        <ul className="grid min-w-0 flex-1 basis-[200px] gap-2.5 text-[14px]">
          {slices.map((s, i) => (
            <li key={i} className="flex items-center gap-2.5">
              <i className="size-2.5 flex-none rounded-sm" style={{ background: s.color }} />
              <span className="min-w-0 flex-1 truncate font-semibold">{s.label}</span>
              <span className="flex-none text-[13px] text-dim tabular-nums">{duration(s.seconds)}</span>
              <span className="w-10 flex-none text-right text-[13px] text-subtle tabular-nums">{percentText(s.percent)}</span>
            </li>
          ))}
        </ul>
      </div>
    </Widget>
  );
}

export default function ToolsView({ data, entries, filters }: ViewProps) {
  if (!entries) {
    // The dashboard summary still includes 30-day language, project, and activity-class totals.
    const selectedLanguages = filters.language?.length
      ? data.languages.filter((language) => filters.language!.includes(language.name))
      : data.languages;
    const projectTotals: Total[] = data.projects.map((project) => ({ name: project.name, counted_s: project.seconds, agent_s: 0 }));
    const languageTotals: Total[] = data.languages.map((language) => ({ name: language.name, counted_s: language.seconds, agent_s: 0 }));
    return (
      <div className="grid min-w-0 gap-3">
        <div className="grid grid-cols-2 gap-3 xl:grid-cols-4">
          <TopTile title="Top project" totals={projectTotals} label={unnamed} />
          <TopTile title="Top language" totals={languageTotals} label={unnamed} brand="language" />
          <StatTile label="Languages reported" value={String(data.languages.filter((language) => language.name !== "").length)} note="In the last 30 days" />
          <StatTile label="Counted work types" value={String(data.classes.length)} note="In the last 30 days" />
        </div>
        <div className="grid min-w-0 gap-3 lg:grid-cols-2">
          <Widget title="Languages" meta="Last 30 days, across all projects. Use the language filter to narrow this list.">
          <BarList
            rows={selectedLanguages.map((l) => ({ key: l.name, label: unnamed(l.name), seconds: l.seconds, color: brandColour("language", l.name) }))}
            empty={filters.language?.length ? "No language in this selection has time in the last 30 days." : "No editor plugin reported a language in the last 30 days."}
          />
          </Widget>
          <Widget title="Kinds of counted time" meta="Last 30 days, across all projects.">
          <BarList
            rows={data.classes.map((item) => ({ key: item.id, label: CLASSES[item.id]?.label ?? item.id, seconds: item.seconds, color: CLASSES[item.id]?.color ?? COLOURS.counted }))}
            empty="No counted time by work type in the last 30 days."
          />
          </Widget>
          <Widget title="Editors">
            <EmptyState title="Editor totals need more detail" text="This view will show counted time by editor when the activity timeline includes editor names." />
          </Widget>
          <Widget title="Operating systems">
            <EmptyState title="System totals need more detail" text="This view will show counted time by system when activity can be matched to the device in use." />
          </Widget>
        </div>
      </div>
    );
  }

  const orderOf = (key: "language" | "editor" | "os") => totalsBy(data.history ?? [], key).map((t) => t.name);

  return (
    <div className="grid min-w-0 gap-3">
      <p className="text-dim">These are shares of your counted time. Agent runtime isn't split by language or editor.</p>
      <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        <TopTile title="Top project" totals={totalsBy(entries, "project")} label={unnamed} />
        <TopTile title="Top language" totals={totalsBy(entries, "language")} label={unnamed} brand="language" />
        <TopTile title="Top editor" totals={totalsBy(entries, "editor")} label={unnamed} brand="editor" />
        <TopTile title="Top system" totals={totalsBy(entries, "os")} label={systemName} brand="os" />
      </div>
      <div className="grid min-w-0 gap-3 lg:grid-cols-2">
        <SharePanel title="Languages" totals={totalsBy(entries, "language")} label={unnamed} order={orderOf("language")} brand="language" />
        <SharePanel title="Editors" totals={totalsBy(entries, "editor")} label={unnamed} order={orderOf("editor")} brand="editor" />
        <SharePanel title="Operating systems" totals={totalsBy(entries, "os")} label={systemName} order={orderOf("os")} brand="os" />
        <SharePanel title="Kinds of counted time" totals={totalsBy(entries, "kind")} label={kindName} order={Object.keys(CLASSES)} />
      </div>
    </div>
  );
}
