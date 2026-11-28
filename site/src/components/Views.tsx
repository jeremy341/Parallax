import type { ReactNode } from "react";
import Wave from "./Wave";
import { day, hm } from "../lib/day";
import { band, wrap } from "./ui";

const ideas = [
  ["Two views of the same hour", "What the machine saw and what the person did, kept side by side so you can see where they disagree.", "Partly built"],
  ["A range, never a score", "A lower bound and an upper bound in place of one confident number. Nothing here can measure effort.", "Prototype"],
  ["Unknown is not zero", "Time that nothing recorded gets its own mark. The tracker does not report it yet.", "Planned"],
];

// The idea behind the name: one real day seen twice (`children` is the chart island), then each part with an honest status.
export default function Views({ children }: { children?: ReactNode }) {
  return (
    <section id="views" className={`${band} !pt-[clamp(88px,9vw,136px)] bg-black`}>
      <Wave edge="top" fill="var(--coal)" />
      <div className={wrap}>
        <div className="grid grid-cols-[1.15fr_1fr] items-end gap-x-16 gap-y-6 max-[861px]:grid-cols-1">
          <h2 className="text-[clamp(44px,5.5vw,76px)] leading-[1.04] font-bold tracking-[-.048em]">One day,<br />seen twice.</h2>
          <p className="max-w-[29em] pb-1 text-[clamp(17px,1.5vw,20px)] leading-[1.6] text-dim">Parallax is the shift you see from two points of view. The agent’s running time and your activity tell different stories about the same day.</p>
        </div>
        <div className="mt-12 grid min-w-0 gap-6 border-y border-line py-7 max-[481px]:mt-9">
          <div className="flex flex-wrap items-baseline justify-between gap-x-8 gap-y-2">
            <h3 className="text-[18px] font-semibold tracking-[-.015em]">A day from our own log</h3>
            <p className="font-mono text-[12px] text-subtle">Elapsed time · {hm(day.spanSeconds)}</p>
          </div>
          <div className="min-h-[384px] min-w-0 max-[481px]:min-h-[444px]">{children}</div>
          <p className="max-w-[78em] border-t border-line pt-4 text-[13px] leading-relaxed text-subtle">
            Running time is not hours of work. “Active” means keyboard or mouse input. It doesn't prove anyone was watching. The current rule counted {hm(day.countedSeconds)}.
          </p>
        </div>

        <h3 className="mt-10 text-[18px] font-semibold">What we’re building toward</h3>
        <ul className="mt-5 border-t border-line">
          {ideas.map(([title, text, status]) => (
            <li key={title} className="grid grid-cols-[1fr_1.4fr_104px] items-baseline gap-x-5 gap-y-2 border-b border-line py-6 max-[861px]:grid-cols-[1fr_auto] max-[481px]:gap-x-3">
              <h4 className="text-[17px] font-semibold tracking-[-.015em]">{title}</h4>
              <p className="text-[14px] leading-relaxed text-dim max-[861px]:col-span-2 max-[861px]:row-start-2">{text}</p>
              <span className="justify-self-end font-mono text-[11px] text-dim max-[861px]:col-start-2 max-[861px]:row-start-1">{status}</span>
            </li>
          ))}
        </ul>
      </div>
    </section>
  );
}
