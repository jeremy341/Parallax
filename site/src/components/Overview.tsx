import type { ReactNode } from "react";
import Logo from "./Logo";
import { day, hm, loggedNotCounted, classNames } from "../lib/day";
import { band, h2, head, lead, wrap } from "./ui";

const top = Math.max(...Object.values(day.classes));
const parts = [
  { weight: day.countedSeconds, colour: "bg-[#0b9fd0]" },
  { weight: loggedNotCounted, colour: "bg-[#b4b4bd]" },
  { weight: day.noRecordSeconds, colour: "bg-[#e0e0e5]" },
];
const stats = [
  ["Logged, not counted", hm(loggedNotCounted)],
  ["Nothing in the log", hm(day.noRecordSeconds)],
  ["Prompt events", day.prompts],
  ["Replies finished", day.replies],
];
const panel = "grid content-start gap-4 rounded-[18px] bg-card p-[22px]";
const panelTitle = "flex items-baseline justify-between text-[18px] font-bold";
const panelNote = "font-mono text-[12px] font-normal text-subtle";

// "What it is": a product window holding the same real day as the hero, broken down. `children` is the hourly chart.
export default function Overview({ children }: { children?: ReactNode }) {
  return (
    <section id="what" className={`${band} bg-coal`}>
      <div className={wrap}>
        <div className={head}>
          <h2 className={h2}>What is Parallax?</h2>
          <p className={lead}>A tracker that runs in the background while you build with agents. It writes down what it saw, then a published rule turns that into time.</p>
        </div>

        <div className="grid grid-cols-[200px_minmax(0,1fr)] overflow-hidden rounded-[22px] bg-black shadow-[0_0_0_1px_var(--line),0_30px_60px_-28px_rgba(0,0,0,.8),0_0_0_6px_rgba(255,255,255,.04)] max-[981px]:grid-cols-1">
          <div className="flex flex-col gap-1 border-r border-line px-3.5 py-[22px] max-[981px]:hidden" aria-hidden="true">
            <p className="flex items-center gap-[9px] px-2.5 pb-[18px] font-bold">
              <Logo className="w-6" />
              Parallax
            </p>
            {["One day", "The rule", "The log"].map((item, i) => (
              <span key={item} className={`rounded-[9px] px-3 py-[9px] text-[14px] ${i === 0 ? "bg-card font-semibold text-ink" : "text-subtle"}`}>{item}</span>
            ))}
          </div>

          <div className="grid gap-4 p-6 max-[621px]:p-3.5">
            <p className="text-[13px] text-subtle">A view of one day from the author's log. The numbers are real; this screen is a drawing, the app does not exist yet.</p>
            <div className="grid grid-cols-2 gap-x-8 gap-y-[22px] rounded-[18px] bg-ink px-7 py-[26px] text-black max-[621px]:grid-cols-1 max-[621px]:p-5">
              <div>
                <p className="text-[13px] text-[#55555e]">Counted</p>
                <p className="my-1 text-[clamp(44px,5vw,66px)] leading-[1.05] font-semibold tracking-[-.045em]">{hm(day.countedSeconds)}</p>
                <p className="text-[13px] text-[#55555e]">out of {hm(day.spanSeconds)} from first to last counted moment</p>
              </div>
              <dl className="grid grid-cols-2 content-center gap-x-5 gap-y-3.5 border-l border-[#d4d4d8] pl-7 max-[621px]:border-t max-[621px]:border-l-0 max-[621px]:pt-4 max-[621px]:pl-0">
                {stats.map(([name, value]) => (
                  <div key={name}>
                    <dt className="text-[13px] text-[#55555e]">{name}</dt>
                    <dd className="mt-0.5 text-[21px] font-bold tracking-[-.02em]">{value}</dd>
                  </div>
                ))}
              </dl>
              <div className="col-span-full flex h-3 gap-0.5 overflow-hidden rounded" aria-hidden="true">
                {parts.map((p) => <i key={p.colour} className={`basis-0 ${p.colour}`} style={{ flexGrow: p.weight }} />)}
              </div>
            </div>

            <div className="grid grid-cols-[minmax(0,3fr)_minmax(0,2fr)] gap-4 max-[981px]:grid-cols-1">
              <div className={panel}>
                <p className={panelTitle}>Through the day <span className={panelNote}>counted per hour</span></p>
                <div className="h-[210px]">{children}</div>
              </div>
              <div className={panel}>
                <p className={panelTitle}>What was counted <span className={panelNote}>rule v8</span></p>
                <ul className="grid gap-3">
                  {Object.entries(day.classes).map(([key, value]) => (
                    <li key={key} className="grid grid-cols-[1fr_auto] gap-x-3 gap-y-[5px] text-[14px]">
                      <span>{classNames[key] ?? key}</span>
                      <span className="font-mono text-[12px] text-dim">{value < 60 ? `${value}s` : hm(value)}</span>
                      <i className="col-span-full h-[7px] overflow-hidden rounded bg-[rgba(255,255,255,.07)]">
                        <b className="block h-full min-w-[3px] rounded bg-cyan" style={{ width: `${(value / top) * 100}%` }} />
                      </i>
                    </li>
                  ))}
                </ul>
              </div>
            </div>
          </div>
        </div>
      </div>
    </section>
  );
}
