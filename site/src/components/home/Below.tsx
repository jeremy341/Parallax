// Everything under the hero: how counting works, an example day, privacy, a few questions and the footer. Quiet and
// short on purpose. Markup only; landing/day.ts lets the day graph be read.
import { duration } from "../../app/format";
import { HourColumns, type HourColumn } from "../../app/ui/HourColumns";
import { hm } from "../../lib/day";
import { exampleAgentSeconds, exampleClock, exampleCountedSeconds, exampleDay } from "../../lib/example-day";
import { REPO, wrap } from "../ui";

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

const privacy = [
  "Your code, prompts and replies are never logged.",
  "The log holds times, project names, file paths and counts.",
  "In local mode it stays on your computer.",
];

const questions = [
  ["Can an agent running alone add time?", "No. Its runtime is shown beside your time and never added to it."],
  ["Does it use AI to judge my work?", "No. The tracker has no model, only a written rule."],
  ["What can’t it tell?", "What you thought, whether you really read a reply, or what a quiet gap was."],
  ["Is it free?", "Yes. AGPL-3.0, and still early."],
];

export default function Below() {
  return (
    <div className="below">
      <section id="how" className={`${wrap} below-part`}>
        <div>
          <h2>How it counts</h2>
          <p>Your prompts, reading, editing and terminal work count; an agent working alone adds nothing.</p>
          <a href="/docs/counting-rule/">The counting rule</a>
        </div>
        <figure className="below-card">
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
      </section>

      <section className={`${wrap} below-part`}>
        <div>
          <h2>Your time beside the agent’s</h2>
          <p className="pair-label">Example day</p>
          <dl className="pair">
            <div><dt>You</dt><dd>{hm(exampleCountedSeconds)}</dd></div>
            <div><dt>Agent</dt><dd>{hm(exampleAgentSeconds)}</dd></div>
          </dl>
          <p>Never added together.</p>
        </div>
        <figure className="below-card" data-day>
          <p className="hc-reading">A full column is 60 minutes. Point at or tap an hour.</p>
          <HourColumns columns={columns} />
          <figcaption>
            An example day, not anyone’s data: your counted time in each hour from {exampleClock(0)} to {exampleClock(columns.length)}.
          </figcaption>
        </figure>
      </section>

      <section className={`${wrap} below-part`}>
        <div>
          <h2>Privacy</h2>
          <a href="/docs/privacy/">What goes into the log</a>
        </div>
        <ul className="plain">
          {privacy.map((line) => <li key={line}>{line}</li>)}
        </ul>
      </section>

      <section className={`${wrap} below-part`}>
        <div>
          <h2>Questions</h2>
          <a href="/docs/faq/">All questions</a>
        </div>
        <div className="asks">
          {questions.map(([question, answer]) => (
            <details key={question}>
              <summary>{question}</summary>
              <p>{answer}</p>
            </details>
          ))}
        </div>
      </section>

      <footer className={`${wrap} below-foot`}>
        <span>AGPL-3.0. Not an official Hack Club product.</span>
        <nav aria-label="Footer">
          <a href="/docs/install/">Install guide</a>
          <a href="/docs/">Docs</a>
          <a href={REPO}>GitHub</a>
          <a href="/docs/credits/">Licence</a>
          <a href="/auth/login?next=%2Fapp%2F">Sign in</a>
        </nav>
      </footer>
    </div>
  );
}
