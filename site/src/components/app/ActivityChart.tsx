import { LineChart, Line } from "@/components/charts/line-chart";
import { Grid } from "@/components/charts/grid";
import { XAxis } from "@/components/charts/x-axis";
import { YAxis } from "@/components/charts/y-axis";
import { ChartTooltip } from "@/components/charts/tooltip";
import { curveStepAfter } from "d3-shape";
import activity from "@/data/activity.json";

const data = activity.rows.map((r) => ({ date: new Date(r.t), agent: r.agent, messages: r.messages }));

// Step curves on purpose: each value is a count for a 15-minute bin, so a smooth line would invent data between bins.
// One real session, per 15 minutes. Cyan is the machine's view (agent events), magenta is the person's view (messages).
export default function ActivityChart() {
  return (
    <div className="h-[360px] w-full">
      <LineChart data={data}>
        <Grid horizontal />
        <Line dataKey="agent" stroke="var(--chart-1)" curve={curveStepAfter} />
        <Line dataKey="messages" stroke="var(--chart-2)" curve={curveStepAfter} />
        <XAxis />
        <YAxis />
        <ChartTooltip />
      </LineChart>
    </div>
  );
}
