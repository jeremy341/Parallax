import { band, h2, head, lead, wrap } from "./ui";

const limits = [
  ["Whether you were thinking", "It sees windows, input and agent events. It can't see attention."],
  ["Whether you learned anything", "Nothing in the log measures learning, difficulty or effort."],
  ["Typing or just the mouse", "A second counts as input whether you wrote code or only nudged the mouse."],
  ["Whether you read the reply", "Its length sets how much reading time can count while you are at the computer. The tracker cannot tell whether you read it."],
  ["Whether the work was any good", "An hour of going in circles and an hour of progress can look the same."],
  ["What happened in the gaps", "With nothing logged, you could have been at lunch or solving it on paper. We don't know."],
];

// Said out loud: what the tracker cannot know.
export default function Limits() {
  return (
    <section id="limits" className={`${band} bg-canvas`}>
      <div className={wrap}>
        <div className={head}>
          <h2 className={h2}>What we can't tell</h2>
          <p className={`${lead} !mt-1.5`}>Every tracker has blind spots. These are ours.</p>
        </div>
        <ul className="mx-auto grid max-w-[1040px] grid-cols-2 gap-x-[clamp(24px,5vw,72px)] max-[761px]:grid-cols-1">
          {limits.map(([title, text]) => (
            <li key={title} className="border-t border-line pt-6 pb-[26px]">
              <h3 className="text-[20px] font-bold tracking-[-.015em]">{title}</h3>
              <p className="mt-1.5 max-w-[42ch] text-dim">{text}</p>
            </li>
          ))}
        </ul>
      </div>
    </section>
  );
}
