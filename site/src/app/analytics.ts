// Pure functions over history entries: date ranges, filters and totals. Every analytics page goes through these.
import type { DayTotal, Entry } from "./types";
import { CLASSES, COLOURS, countedClassDisplay } from "./format.ts";

export const RANGES = [
  ["today", "Today"],
  ["yesterday", "Yesterday"],
  ["week", "This week"],
  ["7", "Last 7 days"],
  ["month", "This month"],
  ["30", "Last 30 days"],
  ["year", "This year"],
  ["365", "Last 12 months"],
  ["custom", "Custom"],
] as const;
export type RangeId = (typeof RANGES)[number][0];

export const FILTERS = [
  ["project", "Project", "No project"],
  ["language", "Language", "No language reported"],
  ["editor", "Editor", "No editor reported"],
  ["os", "System", "Unknown system"],
] as const;
export type FilterKey = (typeof FILTERS)[number][0];
/** The values chosen for each filter. A missing key or an empty list means All; "" is a value of its own. */
export type Filters = Partial<Record<FilterKey, string[]>>;

/** Reads the filters from an address. A key may repeat (project=a&project=b); an old single-value link is one entry. */
export function filtersFrom(params: URLSearchParams): Filters {
  const out: Filters = {};
  for (const [key] of FILTERS) {
    const values = [...new Set(params.getAll(key))];
    if (values.length) out[key] = values;
  }
  return out;
}

/** Writes the filters into an address: one repeated parameter per value, and no parameter for All. */
export function writeFilters(params: URLSearchParams, filters: Filters): void {
  for (const [key] of FILTERS) {
    params.delete(key);
    for (const value of filters[key] ?? []) params.append(key, value);
  }
}

export const iso = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
export const fromIso = (s: string) => {
  const [y, m, d] = s.split("-").map(Number);
  return new Date(y, m - 1, d);
};
export const addDays = (d: Date, n: number) => new Date(d.getFullYear(), d.getMonth(), d.getDate() + n);

/** Every date of the range, oldest first. `today` is the user's today (YYYY-MM-DD). Weeks start on Monday. */
export function datesIn(range: RangeId, today: string, from?: string, to?: string): string[] {
  const end = fromIso(today);
  let first = end;
  let last = end;
  if (range === "yesterday") first = last = addDays(end, -1);
  else if (range === "week") first = addDays(end, -((end.getDay() + 6) % 7));
  else if (range === "7") first = addDays(end, -6);
  else if (range === "month") first = new Date(end.getFullYear(), end.getMonth(), 1);
  else if (range === "30") first = addDays(end, -29);
  else if (range === "year") first = new Date(end.getFullYear(), 0, 1);
  else if (range === "365") first = addDays(end, -364);
  else if (range === "custom") {
    first = from ? fromIso(from) : addDays(end, -29);
    last = to ? fromIso(to) : end;
    if (last > end) last = end;
    if (first < addDays(end, -364)) first = addDays(end, -364);
  }
  const out: string[] = [];
  for (let d = first; d <= last; d = addDays(d, 1)) out.push(iso(d));
  return out;
}

export function applyFilters(entries: Entry[], filters: Filters, dates: string[]): Entry[] {
  const wanted = new Set(dates);
  // Inside one filter the choices are OR, between filters AND. Nothing chosen means All.
  const chosen = FILTERS.flatMap(([key]) => (filters[key]?.length ? [[key, new Set(filters[key])] as const] : []));
  return entries.filter((e) => wanted.has(e.date) && chosen.every(([key, values]) => values.has(e[key])));
}

/** The daily totals available in the selected dates. A short result means some selected dates are not reported. */
export function dailyTotalsInRange(days: DayTotal[], dates: string[]): DayTotal[] {
  const wanted = new Set(dates);
  return days.filter((day) => wanted.has(day.date));
}

export interface Total {
  name: string;
  counted_s: number;
  agent_s: number;
}

/** Totals per value of one field, largest counted time first. */
export function totalsBy(entries: Entry[], key: FilterKey | "kind"): Total[] {
  const map = new Map<string, Total>();
  for (const e of entries) {
    const t = map.get(e[key]) ?? { name: e[key], counted_s: 0, agent_s: 0 };
    t.counted_s += e.counted_s;
    t.agent_s += e.agent_s;
    map.set(e[key], t);
  }
  return [...map.values()].sort((a, b) => b.counted_s - a.counted_s || b.agent_s - a.agent_s);
}

/** Adds two "counted while an agent ran" figures. If either is not reported, so is the sum. */
export const addTogether = (a: number | undefined, b: number | undefined) => (a === undefined || b === undefined ? undefined : a + b);

/** One row per date, in the order given; days with nothing are zeros. together_s is kept only if every entry has it. */
export function perDay(entries: Entry[], dates: string[]): DayTotal[] {
  const reported = entries.length > 0 && entries.every((e) => e.together_s !== undefined);
  const map = new Map<string, DayTotal>(dates.map((date) => [date, { date, counted_s: 0, agent_s: 0, together_s: reported ? 0 : undefined }]));
  for (const e of entries) {
    const row = map.get(e.date);
    if (row) {
      row.counted_s += e.counted_s;
      row.agent_s += e.agent_s;
      row.together_s = addTogether(row.together_s, e.together_s);
    }
  }
  return [...map.values()];
}

export const total = (list: { counted_s: number; agent_s: number; together_s?: number }[]) =>
  list.reduce<{ counted_s: number; agent_s: number; together_s?: number }>(
    (sum, e) => ({ counted_s: sum.counted_s + e.counted_s, agent_s: sum.agent_s + e.agent_s, together_s: addTogether(sum.together_s, e.together_s) }),
    { counted_s: 0, agent_s: 0, together_s: 0 },
  );

/**
 * Colours that tell names apart in donuts. Chosen for contrast and for
 * colour-blind separation between neighbours in this order. Every chart using them also has a named legend.
 */
export const CATEGORY = ["#d9702f", "#8a8a8a", "#eab08a", "#b0b0b0", "#a94d14", "#6e6e6e", "#f2cfb6", "#9c6a4a"];
export const OTHER_COLOUR = "#c8c8c8"; // "Other" is grey: it is not one thing
export const MAX_SLICES = 6; // past this many names, the largest five are shown and the rest become "Other"

/** Display counted kinds without assuming a newer server uses only this client's class list. */
/** Rows for the kinds of counted time, coloured like the "Kinds of counted time" donut, kinds it folds into Other included. */
export function countedKindRows(entries: Entry[]) {
  const totals = totalsBy(entries, "kind");
  const colours = new Map(shareSlices(totals, Object.keys(CLASSES)).map((slice) => [slice.name, slice.colour]));
  return totals
    .filter((total) => total.counted_s > 0)
    .map((total) => {
      const display = countedClassDisplay(total.name);
      return { key: total.name, label: display.label, seconds: total.counted_s, note: display.note, color: colours.get(total.name) ?? OTHER_COLOUR };
    });
}

/**
 * One colour per shown name. A name takes its place in `order` (from the whole history), so changing a filter
 * or range does not repaint it. A name past the eighth place takes the first colour nothing shown is using.
 */
export function colourMap(shown: string[], order: string[]): Map<string, string> {
  const out = new Map<string, string>();
  const used = new Set<number>();
  const take = (name: string, slot: number) => {
    out.set(name, CATEGORY[slot]);
    used.add(slot);
  };
  const waiting: string[] = [];
  for (const name of shown) {
    const place = order.indexOf(name);
    if (place >= 0 && place < CATEGORY.length) take(name, place);
    else waiting.push(name);
  }
  for (const name of waiting) {
    const slot = CATEGORY.findIndex((_, i) => !used.has(i));
    take(name, Math.max(slot, 0));
  }
  return out;
}

export interface Slice {
  name: string; // OTHER_ID for the rest put together
  seconds: number;
  colour: string;
}

/**
 * The slices of a share donut, from totals sorted largest first. Only counted time is used. Past MAX_SLICES names,
 * the largest five keep a slice and the rest become one grey "Other".
 */
export function shareSlices(totals: { name: string; counted_s: number }[], order: string[]): Slice[] {
  const counted = totals.filter((t) => t.counted_s > 0);
  const own = counted.length > MAX_SLICES ? MAX_SLICES - 1 : counted.length;
  const colours = colourMap(counted.slice(0, own).map((t) => t.name), order);
  const slices = counted.slice(0, own).map((t) => ({ name: t.name, seconds: t.counted_s, colour: colours.get(t.name)! }));
  const rest = counted.slice(own).reduce((sum, t) => sum + t.counted_s, 0);
  if (rest > 0) slices.push({ name: OTHER_ID, seconds: rest, colour: OTHER_COLOUR });
  return slices;
}

/** The Monday that starts the week of a date (YYYY-MM-DD). */
export function weekStart(date: string): string {
  const d = fromIso(date);
  return iso(addDays(d, -((d.getDay() + 6) % 7)));
}

/** One bar of "Weeks by project". `seconds` follows the series, in the same order. */
export interface ProjectWeek {
  monday: string; // names the week
  days: number; // how many of its 7 days are inside the range
  seconds: number[];
  total: number;
}

/** A project (or all the rest) in the weekly chart. `key` is safe as a chart data key, which "" is not. */
export interface ProjectSeries {
  key: string;
  id: string; // the project name, or OTHER_ID
  name: string; // "" means no project
  seconds: number;
  colour: string;
}

export const OTHER_ID = "\u0000other";
export const WEEKLY_PROJECTS = 5; // the largest five by counted time keep a colour, the rest become "Other"

/**
 * Counted time per Monday-start week of the range, split by project. Only counted time is used.
 * `order` is every project in the whole history, so a project keeps the colour it has in the projects donut:
 * the colours come from the same names the donut would colour. undefined when nothing was counted.
 */
export function weeksByProject(entries: Entry[], dates: string[], order: string[]): { series: ProjectSeries[]; weeks: ProjectWeek[] } | undefined {
  const counted = totalsBy(entries, "project").filter((t) => t.counted_s > 0);
  if (counted.length === 0) return undefined;
  const colours = new Map(shareSlices(counted, order).map((s) => [s.name, s.colour]));
  const own = counted.slice(0, WEEKLY_PROJECTS);
  const series: ProjectSeries[] = own.map((t, i) => ({ key: `p${i}`, id: t.name, name: t.name, seconds: t.counted_s, colour: colours.get(t.name)! }));
  const rest = counted.slice(WEEKLY_PROJECTS).reduce((sum, t) => sum + t.counted_s, 0);
  if (rest > 0) series.push({ key: "other", id: OTHER_ID, name: "Other", seconds: rest, colour: OTHER_COLOUR });

  const slot = new Map(own.map((t, i) => [t.name, i]));
  const weeks: ProjectWeek[] = [];
  const byMonday = new Map<string, ProjectWeek>();
  for (const date of dates) {
    const monday = weekStart(date);
    let week = byMonday.get(monday);
    if (!week) {
      week = { monday, days: 0, seconds: series.map(() => 0), total: 0 };
      byMonday.set(monday, week);
      weeks.push(week);
    }
    week.days++;
  }
  for (const e of entries) {
    const week = byMonday.get(weekStart(e.date));
    if (!week || e.counted_s <= 0) continue;
    week.seconds[slot.get(e.project) ?? series.length - 1] += e.counted_s;
    week.total += e.counted_s;
  }
  return { series, weeks };
}

/** Counted seconds for each weekday (Monday is row 0) and hour of day (0 to 23), summed over the entries. */
export function weekdayHours(entries: Entry[]): number[][] {
  const grid = Array.from({ length: 7 }, () => Array.from({ length: 24 }, () => 0));
  for (const e of entries) {
    if (e.hour >= 0 && e.hour < 24 && e.counted_s > 0) grid[(fromIso(e.date).getDay() + 6) % 7][e.hour] += e.counted_s;
  }
  return grid;
}

/** The same grid with every `step` hours put together (1 keeps hours, 2 gives twelve columns). `step` divides 24. */
export function mergeHours(grid: number[][], step: number): number[][] {
  return grid.map((row) => Array.from({ length: 24 / step }, (_, c) => row.slice(c * step, c * step + step).reduce((sum, s) => sum + s, 0)));
}

export const USUAL_WEEKS = 8;

/**
 * The usual counted time on this weekday: the average over the previous 8 same weekdays, days with none counted
 * as zero. Only weekdays on or after the earliest history date are used, so a short history is not padded with
 * made-up zeros. `weeks` is how many were used; the average is 0 when none were, or when none had counted time.
 */
export function usualDay(history: Entry[], today: string): { weeks: number; average_s: number; since: string } {
  let since = "";
  const seconds = new Map<string, number>();
  for (const e of history) {
    if (since === "" || e.date < since) since = e.date;
    seconds.set(e.date, (seconds.get(e.date) ?? 0) + e.counted_s);
  }
  let weeks = 0;
  let sum = 0;
  for (let k = 1; k <= USUAL_WEEKS && since !== ""; k++) {
    const date = iso(addDays(fromIso(today), -7 * k));
    if (date < since) break;
    weeks++;
    sum += seconds.get(date) ?? 0;
  }
  return { weeks, average_s: weeks ? sum / weeks : 0, since };
}
