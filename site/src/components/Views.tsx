import Wave from "./Wave";
import { band, lead, wrap } from "./ui";

const ideas = [
  ["Two views of the same hour", "What the machine saw and what the person did, kept side by side so you can see where they disagree.", "Partly built"],
  ["A range, never a score", "A lower bound and an upper bound in place of one confident number. Nothing here can measure effort.", "Prototype"],
  ["Unknown is not zero", "Time that nothing recorded gets its own mark. The “nothing in the log” figure on this page comes from our export script; the tracker does not report it yet.", "Planned"],
];

// The idea behind the name, with an honest status on each part.
export default function Views() {
  return (
    <section id="views" className={`${band} !py-[clamp(120px,11vw,176px)] bg-coal`}>
      <Wave edge="top" fill="var(--black)" />
      <div className={wrap}>
        <div className="grid grid-cols-2 items-end gap-x-12 gap-y-5 max-[861px]:grid-cols-1">
          <h2 className="text-[clamp(46px,7vw,100px)] leading-none font-bold tracking-[-.048em]">
            One hour,
            <br />
            seen twice.
          </h2>
          <p className={`${lead} max-w-[30em]`}>Parallax is the shift you see when you look at one thing from two places. That is the idea we are building toward.</p>
        </div>
        <ul className="mt-[72px] grid grid-cols-3 gap-4 max-[861px]:mt-12 max-[861px]:grid-cols-1">
          {ideas.map(([title, text, status]) => (
            <li key={title} className="grid content-start justify-items-start gap-3 rounded-[18px] bg-card p-6 shadow-lift">
              <span className="inline-block rounded-md bg-[rgba(255,255,255,.07)] px-2 py-1.5 font-mono text-[12px] leading-none text-dim">{status}</span>
              <h3 className="text-[20px] font-bold tracking-[-.015em]">{title}</h3>
              <p className="text-[15px] text-dim">{text}</p>
            </li>
          ))}
        </ul>
      </div>
      <Wave fill="var(--black)" />
    </section>
  );
}
