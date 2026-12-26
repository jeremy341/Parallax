// A donut of counted time with its legend. Pointing at a slice or a row picks out both.
import { useState } from "react";
import { PieCenter } from "@/components/charts/pie-center";
import { PieChart } from "@/components/charts/pie-chart";
import type { PieData } from "@/components/charts/pie-context";
import { PieSlice } from "@/components/charts/pie-slice";
import { duration } from "../format";

export function DonutShare({ slices, label }: { slices: PieData[]; label: string }) {
  const [hover, setHover] = useState<number | null>(null);
  const total = slices.reduce((sum, slice) => sum + slice.value, 0);
  return (
    <div className="project-share-layout">
      <div className="project-share-chart" role="img" aria-label={`Counted time by project: ${slices.map((slice) => `${slice.label} ${duration(slice.value)}`).join(", ")}.`}>
        <PieChart data={slices} size={220} innerRadius={68} padAngle={0.025} hoveredIndex={hover} onHoverChange={setHover}>
          {slices.map((_, index) => <PieSlice key={index} index={index} />)}
          <PieCenter defaultLabel={label}>
            {({ label, value }) => (
              <div className="grid max-w-[120px] justify-items-center text-center">
                <p className="max-w-full break-words text-[12px] text-dim">{label}</p>
                <p className="text-[22px] font-extrabold tracking-[-.035em] tabular-nums">{duration(value)}</p>
              </div>
            )}
          </PieCenter>
        </PieChart>
      </div>
      <ol className="project-share-legend" aria-label="Counted time by project details">
        {slices.map((slice, index) => (
          <li key={slice.label} data-on={hover === index || undefined} onPointerEnter={() => setHover(index)} onPointerLeave={() => setHover(null)}>
            <i aria-hidden="true" style={{ background: slice.color }} />
            <span className="project-share-name">{slice.label}</span>
            <span className="project-share-time">{duration(slice.value)}</span>
            <span className="project-share-percent">{Math.round((slice.value / total) * 100)}%</span>
          </li>
        ))}
      </ol>
    </div>
  );
}
