import Wave from "./Wave";
import { band, h2, head, lead, wrap } from "./ui";

// One entry per log reader in tracker/crates/core/src/sources.
const tools = [
  "Claude Code", "Codex", "Cursor", "GitHub Copilot", "Copilot CLI", "Gemini CLI", "opencode",
  "Cline", "Qwen Code", "Hermes", "Pi", "Amp", "Antigravity", "T3 Code",
];

export default function Tools() {
  return (
    <section id="tools" className={`${band} !py-[clamp(112px,10vw,152px)] overflow-hidden bg-coal`}>
      <Wave edge="top" fill="var(--black)" />
      <div className={`${wrap} ${head} !mb-10`}>
        <h2 className={h2}>Reads the agents you already use</h2>
        <p className={lead}>The code has a log reader for each of these. Not every one has been tried with this build.</p>
      </div>
      <div className={`${wrap} flex justify-center`}>
        <ul className="flex max-w-[980px] flex-wrap justify-center gap-3">
          {tools.map((tool) => (
            <li key={tool} className="rounded-sm bg-card px-4 py-2.5 text-[15px] font-semibold shadow-[inset_0_0_0_1px_var(--line)] sm:px-[22px] sm:py-3.5 sm:text-[17px]">{tool}</li>
          ))}
        </ul>
      </div>
      <Wave fill="var(--black)" />
    </section>
  );
}
