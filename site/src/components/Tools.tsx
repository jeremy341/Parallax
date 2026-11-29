import Wave from "./Wave";
import { band, h2, head, lead, wrap } from "./ui";

// One entry per log reader in tracker/crates/core/src/sources.
const rows = [
  ["Claude Code", "Codex", "Cursor", "GitHub Copilot", "Copilot CLI", "Gemini CLI", "opencode"],
  ["Cline", "Qwen Code", "Hermes", "Pi", "Amp", "Antigravity", "T3 Code"],
];

// Two rows drifting in opposite directions. Under reduced motion they stand still and wrap.
export default function Tools() {
  return (
    <section id="tools" className={`${band} group/tools !py-[clamp(112px,10vw,152px)] overflow-hidden bg-coal`}>
      <Wave edge="top" fill="var(--black)" />
      <div className={`${wrap} ${head} !mb-10`}>
        <h2 className={h2}>Reads the agents you already use</h2>
        <p className={lead}>The code has a log reader for each of these. Not every one has been tried with this build.</p>
        <label className="mt-5 inline-flex cursor-pointer items-center gap-2 text-sm text-dim motion-reduce:hidden">
          <input type="checkbox" className="size-4 accent-cyan" />
          Pause carousel
        </label>
      </div>
      {rows.map((row, r) => (
        <div key={row[0]} className="tools-carousel mt-3.5">
          <div className={`tools-track animate-slide group-has-checked/tools:[animation-play-state:paused] ${r === 1 ? "[animation-direction:reverse]" : ""}`}>
            {[0, 1, 2].map((copy) => (
              <ul key={copy} aria-hidden={copy > 0 || undefined} className="tools-list">
                {row.map((tool) => (
                  <li key={tool} className="rounded-sm bg-card px-[22px] py-3.5 text-[17px] font-semibold whitespace-nowrap shadow-[inset_0_0_0_1px_var(--line)]">{tool}</li>
                ))}
              </ul>
            ))}
          </div>
        </div>
      ))}
      <Wave fill="var(--black)" />
    </section>
  );
}
