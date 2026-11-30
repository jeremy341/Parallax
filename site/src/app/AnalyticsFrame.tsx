// The frame of every analytics page: title, date range and filters (kept in the URL), then the page itself.
import { useState, type ReactNode } from "react";
import { applyFilters, datesIn, filtersFrom, FILTERS, RANGES, writeFilters, type FilterKey, type Filters, type RangeId } from "./analytics";
import { osName } from "./format";
import type { Dashboard, Entry } from "./types";
import { DateRange, type RangeValue } from "./ui/DateRange";
import { MultiSelect } from "./ui/MultiSelect";

export interface ViewProps {
  data: Dashboard;
  /** History in the chosen range with the filters applied. undefined: the server does not send history. */
  entries: Entry[] | undefined;
  dates: string[]; // every date in the chosen range, oldest first
  /** The last 12 months with the filters applied, whatever the range. For the calendar. */
  lastYear: Entry[] | undefined;
  rangeLabel: string;
  /** The filters as chosen in the frame. A missing key or an empty list means All. */
  filters: Filters;
}

function replaceAnalyticsUrl(url: URL) {
  window.history.replaceState(null, "", url);
  // Refresh the links without changing history or scrolling the page.
  window.dispatchEvent(new Event("parallax:navigate"));
}

export default function AnalyticsFrame({ title, data, children }: { title: string; data: Dashboard; children: (props: ViewProps) => ReactNode }) {
  const params = new URLSearchParams(window.location.search);
  const [chosen, setChosen] = useState<RangeValue>(() => ({
    range: RANGES.find(([id]) => id === params.get("range"))?.[0] ?? ("30" as RangeId),
    from: params.get("from") ?? "",
    to: params.get("to") ?? "",
  }));
  const [filters, setFilters] = useState<Filters>(() => filtersFrom(params));
  // An address can name a value the history lacks. It stays in the list for as long as the page is open,
  // so that unticking it does not make its row vanish under the pointer.
  const [named] = useState<Filters>(filters);

  const remember = (changes: Record<string, string | undefined>) => {
    const url = new URL(window.location.href);
    for (const [name, value] of Object.entries(changes)) {
      if (value === undefined) url.searchParams.delete(name);
      else url.searchParams.set(name, value);
    }
    replaceAnalyticsUrl(url);
  };
  const chooseFilter = (key: FilterKey, values: string[]) => {
    const next = { ...filters, [key]: values.length ? values : undefined };
    setFilters(next);
    const url = new URL(window.location.href);
    writeFilters(url.searchParams, next);
    replaceAnalyticsUrl(url);
  };

  const history = data.history;
  const dates = datesIn(chosen.range, data.today.date, chosen.from || undefined, chosen.to || undefined);
  const entries = history && applyFilters(history, filters, dates);
  const lastYear = history && applyFilters(history, filters, datesIn("365", data.today.date));
  const rangeLabel = RANGES.find(([id]) => id === chosen.range)![1];
  const options = (key: FilterKey) => {
    const values = new Set((history ?? []).map((e) => e[key]));
    for (const v of named[key] ?? []) values.add(v);
    return [...values];
  };

  return (
    <div className="grid min-w-0 gap-5">
      <header className="flex flex-wrap items-end justify-between gap-3">
        <h1 className="ui-page-title !text-2xl !leading-tight !tracking-[-.04em] sm:!text-[32px]">{title}</h1>
      </header>
      {history ? (
        <div className="flex flex-wrap items-center gap-2 max-sm:grid max-sm:grid-cols-2" role="group" aria-label="Date range and filters">
          <div className="min-w-0 max-sm:col-span-2">
            <DateRange
              value={chosen}
              today={data.today.date}
              onChange={(next) => {
                setChosen(next);
                remember({ range: next.range, from: next.from || undefined, to: next.to || undefined });
              }}
            />
          </div>
          {FILTERS.map(([key, label, none]) => (
            <MultiSelect
              key={key}
              label={label}
              choices={options(key)
                .map((v) => ({ value: v, label: v === "" ? none : key === "os" ? osName(v) : v }))
                .sort((x, y) => x.label.localeCompare(y.label))}
              selected={filters[key] ?? []}
              onChange={(values) => chooseFilter(key, values)}
            />
          ))}
        </div>
      ) : (
        <p className="text-dim">The server doesn't send history yet, so date ranges and filters aren't available.</p>
      )}
      {children({ data, entries, dates, lastYear, rangeLabel, filters })}
    </div>
  );
}
