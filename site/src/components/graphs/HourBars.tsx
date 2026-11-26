import { Bar } from "@/components/charts/bar";
import { BarChart } from "@/components/charts/bar-chart";
import { BarXAxis } from "@/components/charts/bar-x-axis";
import { Grid } from "@/components/charts/grid";
import { ChartTooltip } from "@/components/charts/tooltip";
import day from "@/data/day.json";
import { Tip } from "./Tip";

// Counted minutes in each hour of the same real day (Bklit bar chart), summed from the 10-minute bins.
const perHour = Math.round(3600 / day.binSeconds);
const data = Array.from({ length: Math.ceil(day.bins.length / perHour) }, (_, h) => ({
  hour: `${h}h`,
  minutes: Math.round(day.bins.slice(h * perHour, (h + 1) * perHour).reduce((sum, b) => sum + b.counted, 0) / 60),
}));

export default function HourBars() {
  return (
    <div className="h-full" role="img" aria-label={`Counted minutes per hour. The busiest hour has ${Math.max(...data.map((d) => d.minutes))} minutes.`}>
      <BarChart data={data} xDataKey="hour" aspectRatio="auto" className="h-full" barGap={0.3} margin={{ top: 8, right: 0, bottom: 28, left: 0 }}>
        <Grid horizontal numTicksRows={3} />
        <Bar dataKey="minutes" fill="var(--cyan)" lineCap={4} />
        <BarXAxis maxLabels={5} />
        <ChartTooltip
          showDatePill={false}
          showDots={false}
          content={({ point }) => (
            <Tip title={`Hour ${point.hour as string}`} rows={[{ name: "Counted", colour: "var(--cyan)", minutes: point.minutes as number }]} />
          )}
        />
      </BarChart>
    </div>
  );
}
