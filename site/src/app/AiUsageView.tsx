// AI usage: tokens reported by the person's AI tools and what they would cost at public list prices. Estimates, not a
// bill. The server takes a date range only, so there are no project or editor filters here.
import { useState, type FormEvent } from "react";
import { Bar } from "@/components/charts/bar";
import { BarChart } from "@/components/charts/bar-chart";
import { BarXAxis } from "@/components/charts/bar-x-axis";
import { ChartTooltip } from "@/components/charts/tooltip";
import { compact, costText, money, NO_PRICE, planCents, type AiUsage, type Spend } from "./ai-usage";
import { datesIn, RANGES, type RangeId } from "./analytics";
import { isDemo, settingsHref, useLoad, useLocation, useMe } from "./api";
import { duration, shortDate } from "./format";
import { change, said } from "./own";
import { sampleAiUsage } from "./sample";
import { Gate, navigateWithinApp } from "./Shell";
import { countTicks, ValueTicks } from "./stack";
import { Button, buttonClass } from "./ui/Button";
import { Facts, PageHead } from "./ui/calm";
import { DataTable } from "./ui/DataTable";
import { DateRange, type RangeValue } from "./ui/DateRange";
import { EmptyState } from "./ui/EmptyState";
import { SegmentedControl } from "./ui/SegmentedControl";
import { Widget } from "./ui/Widget";

/** The range is kept in the address, as on the other Insights pages. */
function useRange(today: string) {
  const [value, setValue] = useState<RangeValue>(() => {
    const params = new URLSearchParams(window.location.search);
    return {
      range: RANGES.find(([id]) => id === params.get("range"))?.[0] ?? ("30" as RangeId),
      from: params.get("from") ?? "",
      to: params.get("to") ?? "",
    };
  });
  const choose = (next: RangeValue) => {
    setValue(next);
    const url = new URL(window.location.href);
    for (const [name, part] of [["range", next.range], ["from", next.from], ["to", next.to]]) {
      if (part) url.searchParams.set(name, part);
      else url.searchParams.delete(name);
    }
    window.history.replaceState(null, "", url);
    window.dispatchEvent(new Event("parallax:navigate"));
  };
  const dates = datesIn(value.range, today, value.from || undefined, value.to || undefined);
  return { value, choose, from: dates[0] ?? today, to: dates[dates.length - 1] ?? today };
}

export default function AiUsageView({ today }: { today: string }) {
  const { value, choose, from, to } = useRange(today);
  const load = useLoad<AiUsage>(`/api/app/ai-usage?from=${from}&to=${to}`, () => sampleAiUsage(from, to));
  return (
    <div className="grid min-w-0 gap-3">
      <PageHead title="AI usage" line={`${shortDate(from)} to ${shortDate(to)}`}>
        Estimates at public API list prices. This is not a bill and not what you paid. Only you see this page.
      </PageHead>
      <div className="flex flex-wrap items-center gap-2" role="group" aria-label="Date range">
        <DateRange value={value} today={today} onChange={choose} />
      </div>
      <Gate load={load}>{(data) => <Usage data={data} />}</Gate>
    </div>
  );
}

function TurnOn() {
  const location = useLocation();
  return <a className="ui-link" href={`${settingsHref(location)}#tokens`} onClick={navigateWithinApp}>Settings, Token stats</a>;
}

function Usage({ data }: { data: AiUsage }) {
  const { totals, collecting } = data;
  if (!data.has_data) {
    return (
      <Widget title={collecting ? "No token counts yet" : "Token counting is off"}>
        {collecting ? (
          <p className="text-dim">Counts appear after a connected computer uploads them. A computer sends about the last 30 days the first time.</p>
        ) : (
          <div className="grid justify-items-start gap-3">
            <p className="text-dim">
              Parallax only stores token counts and model names after you turn this on. Never prompts or replies. Turn on
              “Collect token stats” in <TurnOn />.
            </p>
            <a className={buttonClass("primary")} href={`${settingsHref()}#tokens`} onClick={navigateWithinApp}>Open settings</a>
          </div>
        )}
      </Widget>
    );
  }
  return (
    <>
      {!collecting && <p className="ui-caption" role="status">Token counting is off, so nothing new arrives. These are the counts already stored. Turn it on in <TurnOn />.</p>}
      {totals.tokens.total === 0 ? (
        <Widget title="No tokens in this range"><p className="text-dim">Choose other dates. Older ranges can have counted time and no token counts.</p></Widget>
      ) : <Figures data={data} />}
      <Plan key={String(data.plan_month_cents)} cents={data.plan_month_cents} />
    </>
  );
}

function Figures({ data }: { data: AiUsage }) {
  const { totals } = data;
  const tokens = totals.tokens;
  const selfReported = totals.self_reported;
  return (
    <>
      <section className="hero-card" aria-label="Estimated cost">
        <div className="hero-main">
          <p className="hero-label">Estimated cost at list prices</p>
          <p className="hero-total">{money(totals.cost_usd)}</p>
          {totals.unpriced_tokens > 0 && (
            <p className="ui-caption">
              {totals.cost_usd === null
                ? "None of these tokens are from a model with a known price."
                : `${compact(totals.unpriced_tokens)} tokens are from models with no known price and are left out.`}
            </p>
          )}
          {selfReported && <p className="ui-caption">Some counts come from a tool Parallax has no reader for. They are as that tool reported them.</p>}
        </div>
        <Facts
          items={[
            totals.cost_per_counted_hour_usd === null
              ? { label: "Per counted hour", value: "Not known", missing: true }
              : { label: "Per counted hour", value: money(totals.cost_per_counted_hour_usd), note: "Cost over all counted time" },
            { label: "Counted time", value: duration(totals.counted_s), note: "With or without AI" },
            { label: "Tokens", value: compact(tokens.total), note: "All four kinds together" },
            { label: "Models", value: String(data.models.length) },
          ]}
        />
      </section>

      <Widget title="Tokens by kind" meta="Cache reads are text the model reuses. They are usually by far the largest and the cheapest, so each kind is given as a number.">
        <Facts
          items={([["Input", tokens.input], ["Output", tokens.output], ["Cache write", tokens.cache_write], ["Cache read", tokens.cache_read]] as const).map(
            ([label, n]) => ({ label, value: compact(n), note: `${n.toLocaleString("en-US")} tokens` }),
          )}
        />
      </Widget>

      <PerDay data={data} />

      <div className="two-up">
        <SpendTable title="By model" head="Model" rows={data.models.map((m) => ({ ...m, key: m.model, name: m.model }))} />
        <SpendTable title="By tool" head="Tool" rows={data.tools.map((t) => ({ ...t, key: t.id, name: t.name }))} />
      </div>

      <Widget title="By project" meta="Cost per hour is over each project's counted time.">
        <DataTable caption="Tokens and estimated cost by project" dense stack>
          <thead>
            <tr><th scope="col">Project</th><th scope="col" className="num">Tokens</th><th scope="col" className="num">Estimate</th><th scope="col" className="num">Counted</th><th scope="col" className="num">Per hour</th></tr>
          </thead>
          <tbody>
            {data.projects.map((p) => (
              <tr key={p.project}>
                <th scope="row">{p.project || "No project"}</th>
                <td className="num" data-label="Tokens">{compact(p.tokens.total)}</td>
                <td className="num" data-label="Estimate">{costText(p)}</td>
                <td className="num" data-label="Counted">{duration(p.counted_s)}</td>
                <td className="num" data-label="Per hour">{p.cost_per_counted_hour_usd === null ? "–" : money(p.cost_per_counted_hour_usd)}</td>
              </tr>
            ))}
          </tbody>
        </DataTable>
      </Widget>
    </>
  );
}

function SpendTable({ title, head, rows }: { title: string; head: string; rows: (Spend & { key: string; name: string })[] }) {
  return (
    <Widget title={title}>
      <DataTable caption={`Tokens and estimated cost ${title.toLowerCase()}`} dense>
        <thead>
          <tr><th scope="col">{head}</th><th scope="col" className="num">Tokens</th><th scope="col" className="num">Estimate</th></tr>
        </thead>
        <tbody>
          {rows.map((row) => (
            <tr key={row.key}>
              <th scope="row">{row.name}</th>
              <td className="num">{compact(row.tokens.total)}</td>
              <td className={row.cost_usd === null ? "num text-dim" : "num"}>{costText(row)}</td>
            </tr>
          ))}
        </tbody>
      </DataTable>
    </Widget>
  );
}

// Cache reads would flatten every other token on one scale, so they are a view of their own.
const METRICS = [["cost", "Cost"], ["work", "Input, output, cache write"], ["cache", "Cache read"]] as const;
type Metric = (typeof METRICS)[number][0];

function PerDay({ data }: { data: AiUsage }) {
  const priced = data.totals.cost_usd !== null;
  const [chosen, setMetric] = useState<Metric>("cost");
  const metric: Metric = chosen === "cost" && !priced ? "work" : chosen;
  const value = (d: AiUsage["days"][number]) =>
    metric === "cost" ? d.cost_usd ?? 0 : metric === "cache" ? d.tokens.cache_read : d.tokens.total - d.tokens.cache_read;
  const text = (d: AiUsage["days"][number]) => (metric === "cost" ? costText(d) : `${compact(value(d))} tokens`);
  const format = metric === "cost" ? money : compact;
  const rows = data.days.map((d) => ({ day: shortDate(d.date), n: value(d), text: text(d) }));
  const most = Math.max(...rows.map((r) => r.n), 0);
  const ticks = metric === "cost" ? [0, most / 2, most] : countTicks(most);
  return (
    <Widget title="Per day" actions={<SegmentedControl label="Show per day" value={metric} options={priced ? METRICS : METRICS.slice(1)} onChange={setMetric} />}>
      {most === 0 ? <p className="text-dim">Nothing to draw for this in the range.</p> : (
        <div className="h-[240px]" role="img" aria-label={`Per day. The most in one day is ${format(most)}.`}>
          <BarChart data={rows} xDataKey="day" aspectRatio="auto" className="h-full" barGap={0.25} margin={{ top: 8, right: 0, bottom: 28, left: 56 }}>
            <ValueTicks format={format} values={ticks} />
            <Bar dataKey="n" fill="var(--series)" lineCap={4} />
            <BarXAxis maxLabels={6} />
            <ChartTooltip
              showDatePill={false}
              showDots={false}
              content={({ point }) => (
                <div className="grid min-w-[130px] gap-1 px-3 py-2.5 text-[12px] text-ink">
                  <p className="text-subtle">{point.day as string}</p>
                  <p><b className="tabular-nums">{point.text as string}</b></p>
                </div>
              )}
            />
          </BarChart>
        </div>
      )}
      <div className="sr-only">
        <table>
          <caption>Tokens and estimated cost per day</caption>
          <thead><tr><th scope="col">Date</th><th scope="col">Tokens</th><th scope="col">Estimate</th></tr></thead>
          <tbody>{data.days.filter((d) => d.tokens.total > 0).map((d) => <tr key={d.date}><th scope="row">{d.date}</th><td>{d.tokens.total.toLocaleString("en-US")}</td><td>{d.cost_usd === null ? NO_PRICE : money(d.cost_usd)}</td></tr>)}</tbody>
        </table>
      </div>
    </Widget>
  );
}

function Plan({ cents }: { cents: number | null }) {
  const me = useMe(!isDemo());
  const [saved, setSaved] = useState(cents);
  const [problem, setProblem] = useState("");
  const [note, setNote] = useState("");
  const csrf = me.state === "ready" ? me.data.csrf : "";

  async function save(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setProblem("");
    setNote("");
    const next = planCents(String(new FormData(event.currentTarget).get("price") ?? ""));
    if (next === undefined) return setProblem("Enter a price from 0 to 100000.");
    try {
      await change("/api/app/ai-usage/plan", { month_cents: next, csrf });
      setSaved(next);
      setNote("Saved.");
    } catch (error) {
      setProblem(said(error));
    }
  }

  return (
    <Widget title="Your plan" meta="Optional. What your AI plan costs a month, to read beside the estimate. Only you see it.">
      <p className="mb-2">{saved === null ? "No monthly price set." : <><b>{money(saved / 100)}</b> a month</>}</p>
      <form className="flex flex-wrap items-end gap-2" onSubmit={(e) => void save(e)}>
        <label className="grid gap-1">
          <span className="ui-caption">Price a month, in US dollars</span>
          <input name="price" type="number" min="0" max="100000" step="0.01" className="ui-control w-36" defaultValue={saved === null ? "" : saved / 100} />
        </label>
        <Button type="submit" variant="primary" disabled={!csrf && !isDemo()}>Save</Button>
      </form>
      <p className="ui-caption mt-2" role="status">{note}</p>
      {problem && <p className="ui-caption" role="alert">{problem}</p>}
    </Widget>
  );
}
