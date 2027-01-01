// Everything under the hero: how counting works, an example day, privacy, a few questions and a place to start.
// It keeps the hero's scale: big headings, few words, and orange bands that dissolve in and out through the dither.
// Markup only; landing/day.ts lets the day graph be read.
import { duration } from "../../app/format";
import { HourColumns, type HourColumn } from "../../app/ui/HourColumns";
import { hm } from "../../lib/day";
import { exampleAgentSeconds, exampleClock, exampleCountedSeconds, exampleDay } from "../../lib/example-day";
import { REPO } from "../ui";
import DitherEdge from "./Dither";
import Install from "./Install";

// An example, not anyone's data. The widths are only there to show the order of a turn.
const turn = [
  { name: "Write a prompt", counted: true, size: 3 },
  { name: "Agent works alone", counted: false, size: 5 },
  { name: "Read the reply", counted: true, size: 3 },
  { name: "Edit", counted: true, size: 3 },
];

const columns: HourColumn[] = exampleDay.minutes.map((minutes, i) => ({
  seconds: minutes * 60,
  tick: exampleClock(i).slice(0, 2),
  label: `${exampleClock(i)} to ${exampleClock(i + 1)} · ${duration(minutes * 60)} counted`,
}));

const questions = [
  ["Can an agent running alone add time?", "No. Its runtime is shown beside your time and never added to it."],
  ["Does it use AI to judge my work?", "No. The tracker has no model, only a written rule."],
  ["What can’t it tell?", "What you thought, whether you really read a reply, or what a quiet gap was."],
  ["Is it free?", "Yes. AGPL-3.0, and still early."],
];

export default function Below() {
  return (
    <div className="below">
      <section id="how" className="part">
        <div className="wrap">
          <header className="part-head">
            <h2>Only your time counts.</h2>
            <p>Your prompts, reading, editing and terminal work count. An agent working alone adds nothing.</p>
            <a href="/docs/counting-rule/">The counting rule</a>
          </header>
          <figure className="card">
            <ol className="turn">
              {turn.map(({ name, counted, size }) => (
                <li key={name} data-counted={counted || undefined} style={{ flexGrow: size }}>
                  <i aria-hidden="true" />
                  <span>{name}</span>
                  <small>{counted ? "counted" : "not counted"}</small>
                </li>
              ))}
            </ol>
            <figcaption>An example. Prompting and reading time is estimated.</figcaption>
          </figure>
        </div>
        <DitherEdge id="dither-how" color="var(--hero)" className="part-edge" />
      </section>

      <section id="day" className="part part-orange">
        <div className="wrap">
          <header className="part-head">
            <h2>Your time beside the agent’s.</h2>
            <p>Example day</p>
          </header>
          <dl className="pair">
            <div><dt>You</dt><dd>{hm(exampleCountedSeconds)}</dd></div>
            <div><dt>Agent</dt><dd>{hm(exampleAgentSeconds)}</dd></div>
          </dl>
          <p className="pair-note">Never added together.</p>
          <figure className="card" data-day>
            <p className="hc-reading">A full column is 60 minutes. Point at or tap an hour.</p>
            <HourColumns columns={columns} />
            <figcaption>
              An example day, not anyone’s data: your counted time in each hour from {exampleClock(0)} to {exampleClock(columns.length)}.
            </figcaption>
          </figure>
        </div>
        <DitherEdge id="dither-day" color="var(--canvas)" className="part-edge" />
      </section>

      <section id="privacy" className="part">
        <div className="wrap">
          <header className="part-head">
            <h2>Your work stays yours.</h2>
            <p>In local mode, the log stays on your computer.</p>
            <a href="/docs/privacy/">What goes into the log</a>
          </header>
          <div className="log">
            <div className="card">
              <h3>In the log</h3>
              <ul>
                <li>Times</li>
                <li>Project names</li>
                <li>File paths</li>
                <li>Counts</li>
              </ul>
            </div>
            <div className="card log-never">
              <h3>Never logged</h3>
              <ul>
                <li>Your code</li>
                <li>Your prompts</li>
                <li>The replies</li>
              </ul>
            </div>
          </div>
        </div>
      </section>

      <section id="questions" className="part">
        <div className="wrap part-split">
          <header className="part-head">
            <h2>Questions</h2>
            <a href="/docs/faq/">All questions</a>
          </header>
          <div className="asks">
            {questions.map(([question, answer]) => (
              <details key={question}>
                <summary>{question}</summary>
                <p>{answer}</p>
              </details>
            ))}
          </div>
        </div>
        <DitherEdge id="dither-questions" color="var(--hero)" className="part-edge" />
      </section>

      <section id="start" className="part part-orange part-start">
        <div className="wrap">
          <h2>Start counting.</h2>
          <Install group="os-start" />
          <p className="hero-guide">
            <a href="/docs/install/">Install guide</a>
          </p>
        </div>
        <footer className="wrap below-foot">
          <span>AGPL-3.0. Not an official Hack Club product.</span>
          <nav aria-label="Footer">
            <a href="/docs/">Docs</a>
            <a href={REPO}>GitHub</a>
            <a href="/docs/credits/">Licence</a>
            <a href="/auth/login?next=%2Fapp%2F">Sign in</a>
          </nav>
        </footer>
      </section>
    </div>
  );
}
