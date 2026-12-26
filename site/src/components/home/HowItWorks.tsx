// A made-up hour the visitor repaints: what you did in each five minutes, and whether the agent was running.
// The totals follow docs/counting-rule.md in a simplified form, and landing/sections.ts keeps them live.
// Without the script it is a still, correct picture of the starting hour.
import { REPO, wrap } from "../ui";

type Kind = "type" | "read" | "edit" | "away";

const brushes: [Kind, string][] = [
  ["type", "Typing a prompt"],
  ["read", "Reading a reply"],
  ["edit", "Editing"],
  ["away", "Away or watching"],
];
const word: Record<Kind, string> = { type: "typing", read: "reading", edit: "editing", away: "away" };

// Made up to show the rule. Not anyone's data.
const start: [Kind, boolean][] = [
  ["type", false], ["away", true], ["away", true], ["read", false], ["type", false], ["away", true],
  ["edit", true], ["edit", true], ["away", false], ["read", false], ["type", false], ["away", true],
];
const counted = start.filter(([kind]) => kind !== "away").length * 5;
const ran = start.filter(([, on]) => on).length * 5;

// One entry per log reader in tracker/crates/core/src/sources.
const tools = ["Claude Code", "Codex", "Cursor", "GitHub Copilot", "Copilot CLI", "Gemini CLI", "opencode", "Cline", "Qwen Code", "Hermes", "Pi", "Amp", "Antigravity", "T3 Code"];

export default function HowItWorks() {
  return (
    <section id="how" className="how">
      <div className={wrap} data-hour>
        <h2 className="section-title">How an hour gets counted</h2>
        <p className="section-line">Tap or drag to repaint this made-up hour.</p>

        <div className="hour-bar">
          <fieldset className="hour-brushes">
            <legend className="sr-only">Paint your time with</legend>
            {brushes.map(([kind, name], i) => (
              <label key={kind} data-brush={kind}>
                <input type="radio" name="brush" value={kind} defaultChecked={i === 1} className="sr-only" />
                <i aria-hidden="true" />
                {name}
              </label>
            ))}
          </fieldset>
          <p className="hour-totals" aria-live="polite" aria-atomic="true">
            <span className="hour-counted">
              <strong data-counted-total>{counted}</strong> min counted
            </span>
            <span className="hour-ran">
              <strong data-ran-total>{ran}</strong> min <span data-agent-name>agent</span>, not added
            </span>
          </p>
        </div>

        <ol className="hour" aria-label="The hour, in five minute blocks">
          {start.map(([kind, on], i) => (
            <li key={i}>
              <button type="button" className="hour-you" data-you={kind} data-counted={kind !== "away" ? "" : undefined} tabIndex={i ? -1 : 0}
                aria-label={`Minutes ${i * 5} to ${i * 5 + 5}: ${word[kind]}, ${kind === "away" ? "not counted" : "counted"}`}>
                <span>{kind === "away" ? "" : word[kind]}</span>
              </button>
              <button type="button" className="hour-agent" data-agent={on ? "on" : "off"} aria-pressed={on} tabIndex={i ? -1 : 0}
                aria-label={`Minutes ${i * 5} to ${i * 5 + 5}: agent running`}>
                <span>agent</span>
              </button>
              <small aria-hidden="true">{i % 3 ? "\u00a0" : i * 5}</small>
            </li>
          ))}
        </ol>

        <p className="hour-foot">
          <span data-cap aria-live="polite">A simplified illustration.</span>{" "}
          <a href="/docs/counting-rule/">How time is counted</a>
        </p>

        <div className="tools">
          <h3>It reads these logs</h3>
          <ul>
            {tools.map((tool) => (
              <li key={tool}>
                <button type="button" aria-pressed="false" data-tool>{tool}</button>
              </li>
            ))}
          </ul>
          <p>
            Not all tried with this build. <a href="/app/?demo=1">Sample dashboard</a> <a href={REPO}>GitHub</a>
          </p>
        </div>
      </div>
    </section>
  );
}
