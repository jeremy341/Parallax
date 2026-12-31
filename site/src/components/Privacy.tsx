import { inputHex } from "../lib/day";
import { band, card, h2, wrap } from "./ui";

// A real `present` line from the log, hashes shortened. Fields follow tracker/crates/core/src/event.rs.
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
  ["In the log", "Times, focus classes, project names, relative file paths, commit details, word counts, model names, input seconds, whether the computer is a virtual machine or used remotely, and the server's upload receipts. Supported features can also record reply availability, Markdown document fingerprints, and answer metadata."],
  ["Not in the log", "Your code, your prompts, the agent's replies, window titles, web addresses, screenshots and recordings. Pictures leave your computer only if you turn on picture checks and choose to send them."],
  ["Where it goes", "Local mode keeps the event log on this computer. When linked, recorded events also sync to your Parallax server. WakaTime forwarding is a separate route."],
];

export default function Privacy() {
  return (
    <section id="privacy" className={`${band} bg-canvas`}>
      <div className={`${wrap} grid grid-cols-2 items-center gap-[clamp(32px,6vw,96px)] max-[901px]:grid-cols-1`}>
        <div>
          <h2 className={h2}>Choose where your log goes</h2>
          <dl className="mt-8">
            {rows.map(([name, text]) => (
              <div key={name} className="border-t border-line py-[18px]">
                <dt className="font-bold">{name}</dt>
                <dd className="mt-1.5 max-w-[52ch] text-dim">{text}</dd>
              </div>
            ))}
          </dl>
        </div>
        <div className="min-w-0">
          <figure className={`${card} overflow-hidden`}>
            <figcaption className="flex flex-wrap justify-between gap-x-3 gap-y-1 border-b border-line px-[18px] py-[13px] font-mono text-[12px] text-subtle">
              <span>events-2026-11-25.jsonl</span>
              <span>one line, spread out</span>
            </figcaption>
            <ol className="overflow-x-auto py-3.5">
              {lines.map((line, i) => (
                <li key={line} className={`flex pr-4 whitespace-pre ${line.includes('"input"') ? "bg-accent-tint shadow-[inset_2px_0_0_var(--accent)]" : ""}`}>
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
