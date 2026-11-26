import type { ReactNode } from "react";
import Wave from "./Wave";
import { day, hm } from "../lib/day";
import { band, card, lead, wrap } from "./ui";

const ideas = [
  ["Two views of the same hour", "What the machine saw and what the person did, kept side by side so you can see where they disagree.", "Partly built"],
  ["A range, never a score", "A lower bound and an upper bound in place of one confident number. Nothing here can measure effort.", "Prototype"],
  ["Unknown is not zero", "Time that nothing recorded gets its own mark. The tracker does not report it yet.", "Planned"],
];

// The idea behind the name: one real day seen twice (`children` is the chart island), then each part with an honest status.
export default function Views({ children }: { children?: ReactNode }) {
  const agentHours = Math.floor(day.views.agentSeconds / 3600);
  return (
    <section id="views" className={`${band} !pt-[clamp(120px,11vw,176px)] bg-black`}>
      <Wave edge="top" fill="var(--coal)" />
      <div className={wrap}>
        <div className="grid grid-cols-2 items-end gap-x-12 gap-y-5 max-[861px]:grid-cols-1">
          <h2 className="text-[clamp(46px,7vw,100px)] leading-none font-bold tracking-[-.048em]">
            One hour,
            <br />
            seen twice.
          </h2>
          <p className={`${lead} max-w-[30em]`}>Parallax is the shift you see when you look at one thing from two places. That is the idea we are building toward.</p>
        </div>
        <div className={`${card} mx-auto mt-[72px] grid max-w-[960px] min-w-0 gap-5 !rounded-[22px] p-[clamp(20px,2.6vw,36px)] max-[861px]:mt-12`}>
          <div>
            <h3 className="text-[clamp(24px,2.4vw,32px)] leading-[1.15] font-bold tracking-[-.028em] text-balance">
              Your agent ran {agentHours} hours. <span className="text-magenta">Did you?</span>
            </h3>
            <p className="mt-2 text-[14px] text-dim">One real day from our own log. That's running time, not hours of work.</p>
          </div>
          {/* holds the card's height while the chart loads */}
          <div className="min-h-[388px] min-w-0 max-[481px]:min-h-[440px]">{children}</div>
          <p className="border-t border-line pt-3.5 text-[13px] text-subtle">
            “Active” means keyboard or mouse input. It doesn't prove anyone was watching. The current rule counted {hm(day.countedSeconds)}.
          </p>
        </div>

        <ul className="mt-4 grid grid-cols-3 gap-4 max-[861px]:grid-cols-1">
          {ideas.map(([title, text, status]) => (
            <li key={title} className="grid content-start justify-items-start gap-3 rounded-[18px] bg-card p-6 shadow-lift">
              <span className="inline-block rounded-md bg-[rgba(255,255,255,.07)] px-2 py-1.5 font-mono text-[12px] leading-none text-dim">{status}</span>
              <h3 className="text-[20px] font-bold tracking-[-.015em]">{title}</h3>
              <p className="text-[15px] text-dim">{text}</p>
            </li>
          ))}
        </ul>
      </div>
    </section>
  );
}
