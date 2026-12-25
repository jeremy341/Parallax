// Markup only, rendered at build time. landing/overview-timeline.ts drives it in the browser.
import { useId } from "react";
import { activeAt, clock, duration, initialMinute, intervals, position, readingAt, tracks } from "./landing/timeline-data";
import "./overview-timeline.css";

const phases = ["human", "agent", "guide", "rail"];

export default function OverviewTimeline() {
  const id = useId();
  const minute = initialMinute;
  const active = activeAt(minute);
  const time = clock(minute);

  return (
    <div className="overview-timeline">
      <button
        type="button"
        className="morph-explore"
        aria-controls={`${id}-chart`}
        aria-expanded={false}
      >
        <span>Explore the timeline <span aria-hidden="true">↓</span></span>
      </button>

      <section className="morph-chart" id={`${id}-chart`} aria-labelledby={`${id}-title`} inert>
        <header className="morph-heading">
          <h3 id={`${id}-title`}>An hour with an agent</h3>
          <div>
            <p>Synthetic activity</p>
            <button type="button">
              <span aria-hidden="true">↖</span> Back to mark
            </button>
          </div>
        </header>

        <div className="morph-plot">
          <div aria-hidden="true">
            {Object.entries(tracks).map(([kind, name]) => (
              <div key={kind} className="morph-row" data-kind={kind}>
                <div className="morph-label">
                  {name}
                  <span>{kind === "agent" ? "not counted" : "counted"}</span>
                </div>
                <div className="morph-track">
                  {intervals.filter(span => span.kind === kind).map(span => (
                    <span
                      key={span.start}
                      data-span={intervals.indexOf(span)}
                      className="morph-segment"
                      style={{ left: position(span.start), width: position(span.end - span.start) }}
                      data-target={span.anchor ? kind : undefined}
                      data-active={active.includes(span) ? "" : undefined}
                    />
                  ))}
                </div>
              </div>
            ))}
          </div>

          <div className="morph-axis">
            <label htmlFor={`${id}-minute`}>Scrub the timeline</label>
            <div className="morph-ruler" aria-hidden="true">
              <span className="morph-baseline" data-target="rail" />
              {[0, 15, 30, 45, 60].map(tick => <span key={tick} style={{ left: position(tick) }}>{clock(tick)}</span>)}
            </div>
          </div>
          <div className="morph-scrub">
            <input
              id={`${id}-minute`}
              type="range"
              min={0}
              max={duration}
              step={1}
              defaultValue={minute}
              autoComplete="off"
              aria-valuetext={`${time}. ${readingAt(minute)}.`}
              aria-describedby={`${id}-help`}
            />
            <span className="morph-guide" data-target="guide" style={{ left: position(minute) }} aria-hidden="true" />
            <span className="morph-handle" style={{ left: position(minute) }} aria-hidden="true" />
          </div>
        </div>

        <p id={`${id}-help`} className="sr-only">
          Use the arrow keys to move one minute. Home and End jump to the start and end of the hour.
          Press Escape to return to the Parallax mark.
        </p>
        <div className="morph-reading">
          <time dateTime={time}>{time}</time>
          <ul aria-label="Activity at the selected time">
            {active.length ? active.map(({ kind, label }) => (
              <li key={kind} data-kind={kind}><i aria-hidden="true" /><strong>{tracks[kind]}</strong> · {label}</li>
            )) : <li>No activity at this time</li>}
          </ul>
        </div>
      </section>

      <div className="morph-blocks" aria-hidden="true">
        {phases.map((name) => (
          <span
            key={name}
            data-block={name}
            data-kind={name}
            data-active={active.some(span => span.anchor && span.kind === name) ? "" : undefined}
          />
        ))}
      </div>
    </div>
  );
}
