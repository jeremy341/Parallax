// The importer keeps only provider totals and dates. It never uploads the file, uses its file name,
// or stores metadata, project names, agent prompts, paths, credentials, or individual events.
export type TrackerSource = "kairos" | "hackatime";
export type DateRange = { start: string; end: string };
export type ComparisonTotal = DateRange & { seconds: number };
export type KairosComparison = { source: "kairos"; through: string; days: [string, number][] };
export type HackatimeComparison = { source: "hackatime"; total: ComparisonTotal };
export type TrackerComparison = KairosComparison | HackatimeComparison;

const MAX_BYTES = 32 * 1024 * 1024;
const MAX_DAY_ROWS = 250_000;
const HEAD_BYTES = 4096;

const KAIROS_FORMAT = "kairos-export";
const KAIROS_ERROR = "Choose a Kairos JSON export from Settings.";
const HACKATIME_ERROR = "Choose the Hackatime JSON file from the export ZIP.";

function record(value: unknown): Record<string, unknown> | undefined {
  return typeof value === "object" && value !== null && !Array.isArray(value) ? value as Record<string, unknown> : undefined;
}

function date(value: unknown): value is string {
  if (typeof value !== "string" || !/^[0-9]{4}-[0-9]{2}-[0-9]{2}$/.test(value)) return false;
  const ms = Date.parse(value);
  return Number.isFinite(ms) && new Date(ms).toISOString().slice(0, 10) === value;
}

function seconds(value: unknown): value is number {
  return typeof value === "number" && Number.isFinite(value) && value >= 0 && value <= Number.MAX_SAFE_INTEGER;
}

function calendarDate(value: unknown, timezone: unknown): string | undefined {
  if (typeof value !== "number" || !Number.isFinite(value) || value <= 0 || value > 253402300799) return;
  try {
    const parts = new Intl.DateTimeFormat("en-CA", {
      timeZone: typeof timezone === "string" ? timezone : "UTC",
      year: "numeric", month: "2-digit", day: "2-digit",
    }).formatToParts(new Date(value * 1000));
    const pick = (key: string) => parts.find((part) => part.type === key)?.value;
    const formatted = [pick("year"), pick("month"), pick("day")].join("-");
    return date(formatted) ? formatted : undefined;
  } catch {
    return undefined;
  }
}

function hackatimeTotal(info: Record<string, unknown> | undefined): HackatimeComparison {
  const range = record(info?.date_range);
  if (typeof info?.exported_at !== "string" || !Number.isFinite(Date.parse(info.exported_at)) ||
      !date(range?.start_date) || !date(range?.end_date) || range.start_date > range.end_date ||
      !seconds(info.total_duration_seconds) || !Number.isSafeInteger(info.total_heartbeats)) {
    throw new Error(HACKATIME_ERROR);
  }
  return { source: "hackatime", total: { start: range.start_date, end: range.end_date, seconds: info.total_duration_seconds } };
}

export function parseTrackerExport(value: unknown, source: TrackerSource): TrackerComparison {
  const root = record(value);
  if (source === "kairos") {
    // Kairos crates/server/src/web/export.rs emits globally carved user_days buckets.
    // credit.rs writes agent runtime with class "agent"; it is explicitly not credited time.
    if (root?.format !== KAIROS_FORMAT || root.version !== 1 || !Array.isArray(root.days)) throw new Error(KAIROS_ERROR);
    const through = calendarDate(root.exported_at, record(root.profile)?.timezone);
    if (!through || root.days.length > MAX_DAY_ROWS) throw new Error(KAIROS_ERROR);
    const days = new Map<string, number>();
    for (const raw of root.days) {
      const row = record(raw);
      if (!date(row?.day) || row.day > through || typeof row.class !== "string" || !row.class || !seconds(row.seconds)) {
        throw new Error(KAIROS_ERROR);
      }
      if (row.class === "agent") continue;
      const sum = (days.get(row.day) ?? 0) + row.seconds;
      // Includes longer-than-24-hour clock changes. Refuse corrupt/duplicated totals.
      if (sum > 172_800) throw new Error(KAIROS_ERROR);
      days.set(row.day, sum);
    }
    return { source, through, days: [...days] };
  }

  const info = record(root?.export_info);
  if (root?.format === KAIROS_FORMAT || !Array.isArray(root?.heartbeats) || info?.total_heartbeats !== root.heartbeats.length) {
    throw new Error(HACKATIME_ERROR);
  }
  return hackatimeTotal(info);
}

// Hackatime app/jobs/heartbeat_export_job.rb writes {"export_info":{…},"heartbeats":[…]}: the provider-computed duration
// and the exact export range come first. A long history is hundreds of megabytes of rows, so a big file is read only at
// its two ends. The rows are not counted, so the last bytes are checked to catch a cut-off download.
async function readLargeHackatimeExport(file: Blob): Promise<HackatimeComparison> {
  const head = await file.slice(0, HEAD_BYTES).text();
  const match = /^\s*\{\s*"export_info"\s*:\s*(\{[\s\S]*?\})\s*,\s*"heartbeats"\s*:\s*\[/.exec(head);
  if (!match || !(await file.slice(-64).text()).trimEnd().endsWith("]}")) throw new Error(HACKATIME_ERROR);
  let info: unknown;
  try {
    info = JSON.parse(match[1]);
  } catch {
    throw new Error(HACKATIME_ERROR);
  }
  return hackatimeTotal(record(info));
}

export async function readTrackerExport(file: Blob, source: TrackerSource): Promise<TrackerComparison> {
  const header = new Uint8Array(await file.slice(0, 2).arrayBuffer());
  if (header[0] === 0x50 && header[1] === 0x4b) {
    throw new Error("Unzip the export on your computer, then choose the JSON file inside.");
  }
  if (file.size > MAX_BYTES) {
    if (source === "hackatime") return readLargeHackatimeExport(file);
    throw new Error("This export is over the 32 MB browser limit.");
  }
  let value: unknown;
  try {
    value = JSON.parse(await file.text());
  } catch {
    throw new Error("That file isn’t readable JSON. Choose the original JSON export.");
  }
  return parseTrackerExport(value, source);
}

export function kairosTotal(source: KairosComparison, range: DateRange): ComparisonTotal | undefined {
  const end = range.end <= source.through ? range.end : source.through;
  if (end < range.start) return;
  return {
    start: range.start, end,
    seconds: source.days.reduce((sum, [day, value]) => day >= range.start && day <= end ? sum + value : sum, 0),
  };
}

export function parallaxTotal(
  daily: ReadonlyArray<{ date: string; counted_s: number }>,
  dates: readonly string[],
): ComparisonTotal | undefined {
  if (!dates.length) return;
  const byDate = new Map(daily.map((day) => [day.date, day.counted_s]));
  let total = 0;
  for (const day of dates) {
    const value = byDate.get(day);
    if (value === undefined) return;
    total += value;
  }
  return { start: dates[0], end: dates[dates.length - 1], seconds: total };
}

export const sameRange = (a: DateRange, b: DateRange) => a.start === b.start && a.end === b.end;
