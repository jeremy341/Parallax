import { useEffect, useMemo, useRef, useState } from "react";
import { DayGraph } from "../app/DayGraph";
import { DeviceList } from "../app/pieces";
import { sampleDashboard } from "../app/sample";
import { BarList, DaysChart, Figure, Panel } from "../app/parts";
import { CLASSES, duration } from "../app/format";
import Logo from "./Logo";
import { band, h2, head, lead, wrap } from "./ui";

const steps = [
  ["Build like you always do", "The tracker is made to run in the background and work out the project itself. There is no timer to start."],
  ["It takes notes", "What kind of window is in front, which seconds had input, and counts from your agent's log. Your prompts' text isn't copied."],
  ["You see your time", "A published rule counts your time. How long your agent ran is shown beside it and never added to it."],
];

// The same components the dashboard page uses, filled with the made-up sample data.
function Screen({ step }: { step: number }) {
  const data = useMemo(sampleDashboard, []);
  const screens = [
    <div className="grid gap-4">
      <Panel title="Your computers" note="Once a computer is connected, it reports on its own.">
        <DeviceList devices={data.devices.slice(0, 1)} />
      </Panel>
      <Panel title="Projects" note="Sorted into projects without you choosing one.">
        <BarList rows={data.projects.slice(0, 3).map((p) => ({ key: p.name, label: p.name, seconds: p.seconds }))} empty="No projects yet." />
      </Panel>
    </div>,
    <div className="grid gap-4">
      <Panel title="Today, seen twice" note="What counted and when your agent ran, on one clock.">
        <DayGraph counted={data.today_spans} agent={data.today_detail?.agent} height={150} />
      </Panel>
      <Panel title="How the time was counted" note="Last 30 days.">
        <BarList
          rows={data.classes.slice(0, 4).map((c) => ({ key: c.id, label: CLASSES[c.id].label, seconds: c.seconds, color: CLASSES[c.id].color }))}
          empty="Nothing counted yet."
        />
      </Panel>
    </div>,
    <div className="grid gap-4">
      <div className="grid grid-cols-2 gap-4 max-[481px]:grid-cols-1">
        <Figure label="Today (counted)" value={duration(data.today.counted_s)} note={`Agent ran ${duration(data.today.agent_s)}`} />
        <Figure label="Last 7 days (counted)" value={duration(data.week.counted_s)} note={`Agent ran ${duration(data.week.agent_s)}`} />
      </div>
      <Panel title="Last 30 days">
        <DaysChart days={data.days} />
      </Panel>
    </div>,
  ];
  // All three share one grid cell, so the screen keeps the height of the tallest and nothing below it jumps.
  return (
    <div className="grid">
      {screens.map((screen, i) => (
        <div key={i} id={`what-screen-${i}`} className={`min-w-0 self-center [grid-area:1/1] ${i === step ? "" : "invisible"}`}>
          {screen}
        </div>
      ))}
    </div>
  );
}

// "What it is": three steps beside the product, as Orchard does it. The steps advance while on screen until the
// reader picks one. No autoplay with reduced motion.
export default function Overview() {
  const root = useRef<HTMLElement>(null);
  const [active, setActive] = useState(0);
  const [auto, setAuto] = useState(false);
  const [onScreen, setOnScreen] = useState(false);
  const [mounted, setMounted] = useState(false); // the screen needs the browser: charts measure themselves

  useEffect(() => {
    setMounted(true);
    setAuto(!window.matchMedia("(prefers-reduced-motion: reduce)").matches);
    const watcher = new IntersectionObserver(([entry]) => setOnScreen(entry.isIntersecting), { threshold: 0.35 });
    if (root.current) watcher.observe(root.current);
    return () => watcher.disconnect();
  }, []);

  return (
    <section ref={root} id="what" className={`${band} bg-coal`}>
      <div className={wrap}>
        <div className={head}>
          <h2 className={h2}>What is Parallax?</h2>
          <p className={lead}>A passive time tracker for building with AI agents. It never adds your agent's time to yours.</p>
        </div>

        <div className="grid grid-cols-[minmax(0,2fr)_minmax(0,3fr)] items-center gap-[clamp(24px,4vw,64px)] max-[901px]:grid-cols-1">
          <ol className="grid gap-3">
            {steps.map(([title, text], i) => {
              const open = i === active;
              return (
                <li key={title} data-step>
                  <button
                    type="button"
                    aria-pressed={open}
                    aria-controls={`what-screen-${i}`}
                    onClick={() => { setAuto(false); setActive(i); }}
                    className={`block w-full rounded-2xl px-5 py-4 text-left transition-colors duration-200 ${open ? "bg-card shadow-lift" : "bg-[rgba(255,255,255,.03)] hover:bg-[rgba(255,255,255,.06)]"}`}
                  >
                    <span className="flex items-baseline gap-3.5 text-[19px] font-bold tracking-[-.015em]">
                      <span className="font-mono text-[13px] font-normal text-subtle">{i + 1}</span>
                      {title}
                    </span>
                    <span className="mt-1.5 block pl-[22px] text-dim">{text}</span>
                    <span className="mt-4 ml-[22px] block h-0.5 bg-line">
                      <span
                        className={`block h-full w-0 bg-cyan ${open && auto && onScreen ? "animate-fill" : ""} ${open && !auto ? "!w-full" : ""}`}
                        onAnimationEnd={() => setActive((i + 1) % steps.length)}
                      />
                    </span>
                  </button>
                </li>
              );
            })}
          </ol>

          <figure className="min-w-0">
            <div className="overflow-hidden rounded-[22px] bg-black shadow-lift">
              <div className="flex items-center justify-between gap-3 border-b border-line px-5 py-3.5">
                <span className="flex items-center gap-2.5 font-bold">
                  <Logo className="h-3.5 w-[23px]" />
                  Your time
                </span>
                <span className="rounded-md bg-card-2 px-2.5 py-1 font-mono text-[12px] text-ink">Sample data</span>
              </div>
              <div className="min-h-[470px] p-[clamp(12px,2vw,22px)] [&>div]:h-full">{mounted && <Screen step={active} />}</div>
            </div>
            <figcaption className="mt-3 text-center text-[13px] text-subtle">
              Parts of our dashboard with made-up numbers. It has not run on real tracking yet.
            </figcaption>
          </figure>
        </div>

        <p className="mt-10 text-center">
          <a className="font-semibold underline underline-offset-[5px]" href="/docs/counting-rule/">
            Read exactly how time is counted <span aria-hidden="true">→</span>
          </a>
        </p>
      </div>
    </section>
  );
}
