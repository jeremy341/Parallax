// Computers set side by side, with the total apart. With one computer there is nothing to compare.
import { useState } from "react";
import { useLoad } from "./api";
import { lastDays, type ComputerTimeData } from "./computer-time";
import { duration } from "./format";
import { sampleComputerTime } from "./sample";
import { SeriesList } from "./ui/calm";
import { SegmentedControl } from "./ui/SegmentedControl";
import { Widget } from "./ui/Widget";

const RANGES = [["1", "Today"], ["7", "7 days"], ["30", "30 days"]] as const;

/** `linked` is how many computers the account has. */
export function ComputerTime({ linked }: { linked: number }) {
  // The server answers with the last 30 days unless asked otherwise.
  const load = useLoad<ComputerTimeData>("/api/app/computers/time", sampleComputerTime);
  const [range, setRange] = useState<(typeof RANGES)[number][0]>("7");
  if (load.state === "error") return linked < 2 ? null : <Widget title="Time by computer"><p className="ui-caption" role="alert">Couldn't load time by computer.</p></Widget>;
  if (load.state !== "ready" || (linked < 2 && load.data.computers.length < 2)) return null;
  const { total_s, rows } = lastDays(load.data, Number(range));
  return (
    <Widget title="Time by computer" actions={<SegmentedControl label="Days" value={range} options={RANGES} onChange={setRange} />}>
      <div className="grid min-w-0 gap-3">
        <SeriesList rows={rows} empty="Nothing counted in these days." />
        {rows.length > 0 && <p className="flex justify-between gap-3 font-semibold"><span>Total</span><span>{duration(total_s)}</span></p>}
        <p className="ui-caption">Time on two computers at once counts once in your total.</p>
      </div>
    </Widget>
  );
}
