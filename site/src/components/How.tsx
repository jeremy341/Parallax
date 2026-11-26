import { useEffect, useRef, useState, type ReactNode } from "react";
import Wave from "./Wave";
import { day, hm, classNames, seconds, activeSeconds, inputHex } from "../lib/day";
import { band, h2, wrap } from "./ui";

const steps = [
  ["It notes what kind of window is in front", "A class such as editor, terminal or agent app, and the project. The window's title is not written to the log."],
  ["It notes which seconds had input", "One line a minute, one bit per second. Keyboard and mouse both count, so this means someone was there, not that they were typing."],
  ["It reads your agents' own logs for counts", "When a prompt was sent, how many words it had and how it was laid out, and when the reply finished. The text is not copied."],
  ["A published rule turns that into time", "Typing and reading are estimates from word counts, at assumed speeds of 35 and 230 words a minute. Nobody has measured those speeds yet."],
];
const classes = ["editor", "terminal", "agent_terminal", "agent_app", "web_agent", "testing", "docs", "browser_unknown", "other"];
const top = Math.max(...Object.values(day.classes));
// Neighbouring seconds with input become one bar on the minute track.
const runs: { from: number; length: number }[] = [];
seconds.forEach((on, i) => {
  if (!on) return;
  const last = runs.at(-1);
  if (last && last.from + last.length === i) last.length += 1;
  else runs.push({ from: i, length: 1 });
});
const event = [
  ['"kind"', '"prompt"'],
  ['"harness"', '"…"'],
  ['"words"', "831"],
  ['"pasted"', "…"],
  ['"shape"', '{ "chars": …, "lines": …, "casual": … }'],
  ['"prev"', '"…"'],
  ['"hash"', '"…"'],
];

function Panel({ title, note, children }: { title: string; note?: string; children: ReactNode }) {
  return (
    <div className="rounded-[18px] bg-black p-6 shadow-lift">
      <p className="mb-[18px] flex items-baseline justify-between gap-3 text-[18px] font-bold">
        {title}
        {note && <span className="font-mono text-[12px] font-normal text-subtle">{note}</span>}
      </p>
      {children}
    </div>
  );
}

const panels = [
  <Panel title="Window classes">
    <ul className="flex flex-wrap gap-2">
      {classes.map((c) => (
        <li key={c} className={`rounded-lg px-[11px] py-2 font-mono text-[13px] ${c === "agent_terminal" ? "bg-ink text-black" : "bg-card text-dim"}`}>{c}</li>
      ))}
    </ul>
  </Panel>,
  <Panel title="One real minute" note={`${activeSeconds}/60`}>
    <div className="relative h-11 overflow-hidden rounded-[10px] bg-[rgba(255,255,255,.07)]" role="img" aria-label={`Input in ${activeSeconds} of 60 seconds`}>
      {runs.map((r) => <i key={r.from} className="absolute inset-y-0 rounded-[5px] bg-magenta" style={{ left: `${(r.from / 60) * 100}%`, width: `${(r.length / 60) * 100}%` }} />)}
    </div>
    <p className="mt-2 flex justify-between text-[12px] text-subtle"><span>0 s</span><span>60 s</span></p>
    <p className="mt-[18px] font-mono text-[13px] [overflow-wrap:anywhere] text-dim">"input": "{inputHex}"</p>
  </Panel>,
  <Panel title="A prompt, as logged" note="values shortened">
    <dl className="font-mono text-[13px] leading-[2]">
      {event.map(([key, value]) => (
        <div key={key} className="flex gap-3.5">
          <dt className="min-w-[10ch] text-subtle">{key}</dt>
          <dd className="[overflow-wrap:anywhere] text-ink">{value}</dd>
        </div>
      ))}
    </dl>
  </Panel>,
  <Panel title="The same real day" note={hm(day.countedSeconds)}>
    <ul className="grid gap-3.5">
      {Object.entries(day.classes).slice(0, 5).map(([key, value]) => (
        <li key={key} className="grid grid-cols-[1fr_auto] gap-x-3 gap-y-1.5 text-[14px]">
          <span>{classNames[key] ?? key}</span>
          <span className="font-mono text-[12px] text-dim">{hm(value)}</span>
          <i className="col-span-full h-2 overflow-hidden rounded bg-[rgba(255,255,255,.07)]"><b className="block h-full rounded bg-cyan" style={{ width: `${(value / top) * 100}%` }} /></i>
        </li>
      ))}
    </ul>
  </Panel>,
];

// Steps on the left, a live panel on the right. Steps advance while on screen until the reader picks one.
// No autoplay with reduced motion. Without JavaScript every step and panel is shown.
export default function How() {
  const root = useRef<HTMLElement>(null);
  const [active, setActive] = useState(0);
  const [auto, setAuto] = useState(false);
  const [onScreen, setOnScreen] = useState(false);

  useEffect(() => {
    setAuto(!window.matchMedia("(prefers-reduced-motion: reduce)").matches);
    const watcher = new IntersectionObserver(([entry]) => setOnScreen(entry.isIntersecting), { threshold: 0.4 });
    if (root.current) watcher.observe(root.current);
    return () => watcher.disconnect();
  }, []);

  return (
    <section ref={root} id="how" className={`${band} bg-black`}>
      <Wave edge="top" fill="var(--coal)" />
      <div className={`${wrap} grid grid-cols-2 items-center gap-[clamp(32px,6vw,96px)] max-[901px]:grid-cols-1`}>
        <div>
          <h2 className={h2}>How it counts an hour</h2>
          <ol className="mt-9 grid gap-1.5">
            {steps.map(([title, text], i) => {
              const open = i === active;
              return (
                <li key={title} data-step className={`rounded-2xl px-5 py-1 transition-colors duration-200 ${open ? "bg-card" : ""}`}>
                  <h3>
                    <button
                      type="button"
                      aria-expanded={open}
                      aria-controls={`panel-${i}`}
                      onClick={() => { setAuto(false); setActive(i); }}
                      className={`flex w-full items-baseline gap-3.5 py-3.5 text-left text-[18px] font-semibold hover:text-ink focus-visible:rounded-md focus-visible:outline-offset-2 ${open ? "text-ink" : "text-subtle"}`}
                    >
                      <span className="font-mono text-[13px] font-normal">{i + 1}</span>
                      {title}
                    </button>
                  </h3>
                  <div className={`pb-[18px] pl-[22px] [@media(scripting:none)]:block ${open ? "block" : "hidden"}`}>
                    <p className="max-w-[46ch] text-dim">{text}</p>
                    <i className="mt-4 block h-0.5 bg-line [@media(scripting:none)]:hidden">
                      <b
                        className={`block h-full w-0 bg-ink ${open && auto && onScreen ? "animate-fill" : ""}`}
                        onAnimationEnd={() => setActive((i + 1) % steps.length)}
                      />
                    </i>
                  </div>
                </li>
              );
            })}
          </ol>
        </div>

        <div className="grid min-h-[460px] rounded-3xl bg-[radial-gradient(120%_90%_at_70%_10%,#2c2c38,var(--coal)_70%)] p-[clamp(16px,4vw,44px)] shadow-[inset_0_0_0_1px_var(--line)] max-[901px]:min-h-[420px]">
          {panels.map((panel, i) => (
            <div key={i} id={`panel-${i}`} data-panel className={`min-w-0 self-center [@media(scripting:none)]:block ${i === active ? "block" : "hidden"}`}>
              {panel}
            </div>
          ))}
        </div>
      </div>
    </section>
  );
}
