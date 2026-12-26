// Type in the box and watch what a log line would hold: which seconds had input, never the words.
// The line starts as a real one. landing/sections.ts runs the demo and never reads the box.
import { inputHex } from "../../lib/day";
import { wrap } from "../ui";

// A real `present` line, hashes shortened. Fields follow tracker/crates/core/src/event.rs.
const fields = [
  ["v", "1", "Format version."],
  ["ts", "1795646269.531", "When, in Unix time."],
  ["kind", '"present"', "What happened: there was input."],
  ["input", `"${inputHex}"`, "Sixty bits, one for each second of that minute."],
  ["prev", '"6933350c…2e2afa"', "The hash of the line before."],
  ["hash", '"19d58103…a174d2"', "The hash of this line."],
];

// Bit i of `input` is second i of the minute.
const bits = BigInt(`0x${inputHex}`);
const seconds = Array.from({ length: 60 }, (_, i) => ((bits >> BigInt(i)) & 1n) === 1n);
const busy = seconds.filter(Boolean).length;

// From docs/privacy.md.
const never = ["Your code", "Your prompts", "The agent’s replies", "Window titles", "Web addresses", "Screenshots"];

const commands = [
  ["Keep a folder out", "parallax exclude ./client-work"],
  ["Pause tracking", "parallax pause 30m"],
  ["Check the log", "parallax verify"],
];

export default function LogSheet() {
  return (
    <section id="privacy" className="log">
      <div className={wrap} data-demo>
        <h2 className="section-title">What it writes down</h2>
        <p className="section-line">Type something. Only the seconds show up, never your words.</p>

        <div className="log-sheet">
          <div className="log-type">
            <label htmlFor="log-box">Try it</label>
            <textarea id="log-box" rows={5} placeholder="Type anything here" autoComplete="off" autoCorrect="off" autoCapitalize="off" spellCheck={false} />
            <p>Demo only. Nothing is sent or stored.</p>
          </div>

          <div className="log-out">
            <p className="log-which" data-which data-demo-text="Your demo line">A real line from the log</p>
            <p className="log-line">
              <code>{"{"}</code>
              {fields.map(([name, value, meaning], i) => (
                <button key={name} type="button" data-field={name} data-meaning={meaning} aria-describedby="log-meaning">
                  <span>"{name}":</span> <b>{value}</b>
                  {i < fields.length - 1 ? "," : ""}
                </button>
              ))}
              <code>{"}"}</code>
            </p>
            <p id="log-meaning" className="log-meaning" aria-live="polite">Tap a field.</p>
            <div className="log-seconds" aria-hidden="true">
              {seconds.map((on, i) => <i key={i} data-on={on ? "" : undefined} />)}
            </div>
            <p className="log-count">
              <strong data-busy>{busy}</strong> of 60 seconds had input
            </p>
          </div>
        </div>

        <div className="log-never">
          <h3>Never written</h3>
          <ul>
            {never.map((name) => (
              <li key={name}>
                {name}
                <i aria-hidden="true" />
              </li>
            ))}
          </ul>
        </div>

        <details className="log-more">
          <summary>Where it goes, and your switches</summary>
          <div>
            <p>
              Local mode keeps the log on this computer. A linked computer also sends events to your Parallax server. WakaTime forwarding is a separate route.
            </p>
            <p>
              The log can hold times, focus classes, project names, relative file paths, commit details, word counts, model names and input seconds, plus reply availability, Markdown document
              fingerprints and answer metadata where supported.
            </p>
            <dl>
              {commands.map(([what, command]) => (
                <div key={command}>
                  <dt>{what}</dt>
                  <dd>{command}</dd>
                </div>
              ))}
            </dl>
            <a href="/docs/privacy/">Everything that is recorded</a>
          </div>
        </details>
      </div>
    </section>
  );
}
