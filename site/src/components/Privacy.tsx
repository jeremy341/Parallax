import { inputHex } from "../lib/day";
import { band, card, h2, wrap } from "./ui";

// A real `present` line from the log, hashes shortened. Fields follow parallax-kairos/crates/core/src/event.rs.
const lines = [
  "{",
  '  "v": 1,',
  '  "ts": 1795646269.531,',
  '  "kind": "present",',
  `  "input": "${inputHex}",`,
  '  "prev": "6933350c…2e2afa",',
  '  "hash": "19d58103…a174d2"',
  "}",
];
const rows = [
  ["In the log", "Times, the class of the front window, project names, paths of saved and committed files, line counts, commit ids, word counts, model names, and which seconds had input."],
  ["Not in the log", "Your code, your prompts, the agent's replies, window titles, web addresses, and screenshots."],
  ["Where it goes", "There is no Parallax server right now, so the log stays on your disk. If your editor already sends WakaTime heartbeats, they are passed on to where they went before."],
];

export default function Privacy() {
  return (
    <section id="privacy" className={`${band} bg-black`}>
      <div className={`${wrap} grid grid-cols-2 items-center gap-[clamp(32px,6vw,96px)] max-[901px]:grid-cols-1`}>
        <div>
          <h2 className={h2}>Your work stays on your computer</h2>
          <dl className="mt-8">
            {rows.map(([name, text]) => (
              <div key={name} className="border-t border-line py-[18px]">
                <dt className="font-bold">{name}</dt>
                <dd className="mt-1.5 max-w-[52ch] text-dim">{text}</dd>
              </div>
            ))}
          </dl>
        </div>
        <div className="min-w-0 rounded-3xl bg-[radial-gradient(120%_90%_at_30%_10%,#2c2c38,var(--coal)_70%)] p-[clamp(16px,4vw,44px)] shadow-[inset_0_0_0_1px_var(--line)]">
          <figure className={`${card} overflow-hidden !bg-black`}>
            <figcaption className="flex flex-wrap justify-between gap-x-3 gap-y-1 border-b border-line px-[18px] py-[13px] font-mono text-[12px] text-subtle">
              <span>events-2026-11-25.jsonl</span>
              <span>one line, spread out</span>
            </figcaption>
            <ol className="overflow-x-auto py-3.5">
              {lines.map((line, i) => (
                <li key={line} className={`flex pr-4 whitespace-pre ${line.includes('"input"') ? "bg-[rgba(255,79,159,.13)] shadow-[inset_2px_0_0_var(--magenta)]" : ""}`}>
                  <span className="w-11 flex-none pr-4 text-right font-mono text-[13px] leading-[2] text-subtle" aria-hidden="true">{i + 1}</span>
                  <code className="font-mono text-[13px] leading-[2]">{line}</code>
                </li>
              ))}
            </ol>
          </figure>
        </div>
      </div>
    </section>
  );
}
