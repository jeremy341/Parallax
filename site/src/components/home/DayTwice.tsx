import type { ReactNode } from "react";
import { day, hm } from "../../lib/day";
import { card, h2, wrap } from "../ui";

// One real day seen twice. `children` is the mirror chart; landing/behaviour.ts reads out its columns.
export default function DayTwice({ children }: { children?: ReactNode }) {
  return (
    <section id="views" className="border-t border-line py-[clamp(64px,8vw,104px)]">
      <div className={wrap}>
        <h2 className={`${h2} text-center`}>One day, seen twice.</h2>
        <p className="mx-auto mt-4 max-w-[58ch] text-center text-[clamp(16px,1.35vw,19px)] text-balance text-dim">
          A real day from the author’s own log, {hm(day.spanSeconds)} from first counted moment to last.
        </p>
        <div className={`${card} mt-10 grid min-w-0 gap-6 p-[clamp(18px,3vw,32px)]`}>
          <div className="min-h-[420px] min-w-0 max-[481px]:min-h-[440px]">{children}</div>
          <p className="border-t border-line pt-4 text-[13px] leading-relaxed text-subtle">
            “Active” means keyboard or mouse input. It is not counted time, and it doesn’t prove anyone was watching. Agent running time is not hours of work.
            This day was exported under the earlier {day.rule.toUpperCase()} rule, which counted {hm(day.countedSeconds)} of it. The current rule, V11, is different.
          </p>
        </div>
      </div>
    </section>
  );
}
