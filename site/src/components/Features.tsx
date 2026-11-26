import { band, h2, head, lead, wrap } from "./ui";

const cards = [
  { wide: true, title: "Check the log yourself", text: "Every event carries the hash of the one before it, so editing a line, or cutting one from the middle, breaks the chain.", lines: ["$ parallax verify --date 2026-11-25", "ok: 14633 events in 1 file(s), chain intact"] },
  { title: "Replay the rules", text: "Count the same day under an older or newer rule and compare.", lines: ["$ parallax report --rule v7", "$ parallax report --rule v8"] },
  { title: "Keep folders out", text: "An excluded folder is left out of the log completely.", lines: ["$ parallax exclude ./client-work", "$ parallax exclude --list"] },
  { title: "Pause it", text: "Stop tracking for a while, then pick it back up.", lines: ["$ parallax pause 1h", "$ parallax resume"] },
  { title: "Find what's wrong", text: "Ask it what it can and cannot see on this computer.", lines: ["$ parallax doctor", "$ parallax status"] },
];
const extra = ["WakaTime heartbeats passed on", "Git commits as evidence", "Browser extension (unpublished)", "GNOME Shell extension", "Tray icon", "AGPL-3.0"];

// A bento of things the code does today, each with a small piece of the real command line.
export default function Features() {
  return (
    <section id="features" className={`${band} bg-black`}>
      <div className={wrap}>
        <div className={head}>
          <h2 className={h2}>In the code today</h2>
          <p className={lead}>These come from the tracker and its command line. It has not been tested end to end on every system.</p>
        </div>
        <ul className="grid grid-cols-6 gap-4">
          {cards.map((c) => (
            <li key={c.title} className={`flex flex-col gap-2.5 rounded-[18px] bg-coal p-6 shadow-[inset_0_0_0_1px_var(--line)] max-[901px]:col-span-6 ${c.wide ? "col-span-4" : "col-span-2"}`}>
              <h3 className="text-[19px] font-bold tracking-[-.015em]">{c.title}</h3>
              <p className="text-[15px] text-dim">{c.text}</p>
              <pre className="mt-auto overflow-x-auto rounded-[11px] bg-black px-4 py-3.5 shadow-[inset_0_0_0_1px_var(--line)] [scrollbar-width:thin]">
                <code className="font-mono text-[12.5px] leading-[1.9] text-ink">{c.lines.join("\n")}</code>
              </pre>
            </li>
          ))}
        </ul>
        <p className="mt-14 mb-4 text-center text-[13px] font-bold tracking-[.12em] text-subtle uppercase">Also in the box</p>
        <ul className="mx-auto flex max-w-[760px] flex-wrap justify-center gap-2.5">
          {extra.map((item) => (
            <li key={item} className="rounded-[9px] bg-coal px-3.5 py-2 text-[14px] shadow-[inset_0_0_0_1px_var(--line)]">{item}</li>
          ))}
        </ul>
      </div>
    </section>
  );
}
