// One real day seen twice, in one-minute slices. A handle pulls the agent's view off yours and lays it back over,
// and any half hour can be read by pointing, dragging or the arrow keys. The two are overlapped, never stacked.
import type { CSSProperties } from "react";
import { duration } from "../../app/format";
import { day, hm } from "../../lib/day";
import { wrap } from "../ui";

const { views } = day;

/** Time since the day's first counted moment: the data carries no clock times. */
const into = (seconds: number) => (seconds % 3600 === 0 ? `${seconds / 3600}h` : hm(seconds));

const columns = views.bins.map((bin, i) => {
  const start = i * views.binSeconds;
  return {
    tick: start % (4 * 3600) === 0 ? `${start / 3600}h` : "",
    name: `${into(start)} to ${into(start + views.binSeconds)}`,
    up: bin.you * 60,
    both: bin.both * 60,
    down: bin.agent * 60,
    // Whole minute slices. A shorter stretch still shows as a sliver.
    slices: { you: Math.round(bin.you), both: Math.round(bin.both), agent: Math.round(bin.agent) },
  };
});

const figures = [
  { key: "you", name: "you active", seconds: views.youSeconds },
  { key: "agent", name: "agent running", seconds: views.agentSeconds },
  { key: "both", name: "both at once", seconds: views.bothSeconds },
];

const size = (minutes: number, seconds: number) =>
  ({ height: seconds <= 0 ? 0 : minutes ? `calc(var(--slice) * ${minutes})` : "2px" }) as CSSProperties;

const label = `One real day. There was keyboard or mouse input during ${hm(views.youSeconds)}, the agent was running for ${hm(views.agentSeconds)}, and both happened at once for ${hm(views.bothSeconds)}.`;
const hint = "Point or drag to read.";

export default function DayTwice() {
  return (
    <section id="views" className="day">
      <div className={wrap} data-day>
        <div className="day-head">
          <div>
            <h2 className="section-title">One day, seen twice.</h2>
            <p className="section-line">A real day from the author’s own log.</p>
          </div>
          <dl className="day-figures">
            {figures.map(({ key, name, seconds }) => (
              <div key={key}>
                <dd>{hm(seconds)}</dd>
                <dt>
                  <i aria-hidden="true" className={`swatch swatch-${key}`} />
                  {name}
                </dt>
              </div>
            ))}
          </dl>
        </div>

        <div className="day-controls">
          <label className="day-pull">
            <span>Overlap</span>
            <input type="range" min="0" max="100" defaultValue="100" aria-label="Pull the two views apart" />
            <span>Apart</span>
          </label>
          <p className="day-readout" data-hint={hint} aria-hidden="true">{hint}</p>
        </div>

        <figure className="day-chart">
          <div className="day-columns" role="slider" tabIndex={0} aria-label={`${label} Arrow keys read each half hour.`}
            aria-valuemin={1} aria-valuemax={columns.length} aria-valuenow={1} aria-valuetext={hint}>
            {columns.map((c) => (
              <div key={c.name} data-readout={`${c.name}: you ${duration(c.up)}, agent ${duration(c.down)}, both ${duration(c.both)}`}>
                <div className="day-up">
                  <i className="slice-you" style={size(c.slices.you - c.slices.both, c.up - c.both)} />
                  <i className="slice-both" style={size(c.slices.both, c.both)} />
                </div>
                <span className="day-tick">{c.tick}</span>
                <div className="day-down">
                  <i className="slice-agent" style={size(c.slices.agent, c.down)} />
                </div>
              </div>
            ))}
          </div>
        </figure>

        <p className="day-note">
          “Active” is not “counted”: the older {day.rule.toUpperCase()} rule counted {hm(day.countedSeconds)}.
        </p>
        <details className="day-table">
          <summary>Show as a table</summary>
          <table>
            <caption className="sr-only">{label}</caption>
            <thead>
              <tr>
                {["Time", "You active", "Agent running", "Both at once"].map((head) => <th key={head} scope="col">{head}</th>)}
              </tr>
            </thead>
            <tbody>
              {columns.filter((c) => c.up > 0 || c.down > 0).map((c) => (
                <tr key={c.name}>
                  <th scope="row">{c.name}</th>
                  {[c.up, c.down, c.both].map((seconds, i) => <td key={i}>{duration(seconds)}</td>)}
                </tr>
              ))}
            </tbody>
          </table>
        </details>
      </div>
    </section>
  );
}
