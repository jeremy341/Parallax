import { REPO, card, h2, wrap } from "../ui";

const steps = [
  ["Build like you always do", "The tracker is made to run in the background and work out the project itself. There is no timer to start."],
  ["It takes notes", "What kind of window is in front, which seconds had input, and counts from your agent’s log. Your prompts’ text isn’t copied."],
  ["A written rule counts", "Prompts you type, replies you read at the computer, your own editing, terminal and testing time, and short gaps between them. An agent running alone adds nothing."],
];

// One entry per log reader in tracker/crates/core/src/sources.
const tools = ["Claude Code", "Codex", "Cursor", "GitHub Copilot", "Copilot CLI", "Gemini CLI", "opencode", "Cline", "Qwen Code", "Hermes", "Pi", "Amp", "Antigravity", "T3 Code"];

const link = "py-1.5 underline underline-offset-[5px]";

export default function HowItWorks() {
  return (
    <section id="how" className="py-[clamp(56px,7vw,96px)]">
      <div className={`${wrap} text-center`}>
        <h2 className={h2}>How it works</h2>
        <ol className="mt-10 grid grid-cols-3 gap-4 text-left max-[861px]:grid-cols-1">
          {steps.map(([title, text]) => (
            <li key={title} className={`${card} p-[clamp(22px,2.4vw,32px)]`}>
              <h3 className="text-[20px] font-bold tracking-[-.015em]">{title}</h3>
              <p className="mt-2 max-w-[40ch] text-dim">{text}</p>
            </li>
          ))}
        </ol>

        <p className="mx-auto mt-10 max-w-[78ch] text-[15px] text-balance text-dim">
          <strong className="font-semibold text-ink">It has log readers for</strong> {tools.slice(0, -1).join(", ")} and {tools.at(-1)}.
          Not every one has been tried with this build.
        </p>

        <p className="mt-5 flex flex-wrap justify-center gap-x-7 gap-y-1 font-semibold">
          <a className={link} href="/docs/counting-rule/">How time is counted</a>
          <a className={link} href="/app/?demo=1">Dashboard with sample data</a>
          <a className={link} href={REPO}>Source on GitHub</a>
        </p>
      </div>
    </section>
  );
}
