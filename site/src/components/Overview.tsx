import OverviewTimeline from "./OverviewTimeline";
import { band, btn, h2, head, lead, wrap } from "./ui";

const steps = [
  ["Build like you always do", "The tracker is made to run in the background and work out the project itself. There is no timer to start."],
  ["It takes notes", "What kind of window is in front, which seconds had input, and counts from your agent's log. Your prompts' text isn't copied."],
  ["You see your time", "A published rule counts your time. How long your agent ran is shown beside it and never added to it."],
];

export default function Overview() {
  return (
    <section id="what" className={`${band} bg-coal`}>
      <div className={wrap}>
        <div className={head}>
          <h2 className={h2}>What is Parallax?</h2>
          <p className={lead}>A passive time tracker for building with AI agents. It never adds your agent's time to yours.</p>
        </div>

        <div className="grid grid-cols-[minmax(0,2fr)_minmax(0,3fr)] items-center gap-[clamp(24px,4vw,64px)] max-[901px]:grid-cols-1">
          <ol className="grid gap-3">
            {steps.map(([title, text], i) => (
              <li key={title} className="rounded-lg bg-[rgba(255,255,255,.03)] px-5 py-4">
                <h3 className="flex items-baseline gap-3.5 text-[19px] font-bold tracking-[-.015em]">
                  <span aria-hidden="true" className="font-mono text-[13px] font-normal text-subtle">{i + 1}</span>
                  {title}
                </h3>
                <p className="mt-1.5 pl-[22px] text-dim">{text}</p>
              </li>
            ))}
          </ol>

          <OverviewTimeline />
        </div>

        <div className="flex flex-wrap items-center justify-center gap-x-6 gap-y-4 pt-8 text-center">
          <a className={btn} href="/app/?demo=1">Try the public demo <span aria-hidden="true">→</span></a>
          <a className="font-semibold underline underline-offset-[5px]" href="/docs/counting-rule/">
            Read exactly how time is counted <span aria-hidden="true">→</span>
          </a>
        </div>
      </div>
    </section>
  );
}
