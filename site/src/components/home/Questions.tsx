import { REPO, h2, wrap } from "../ui";

const items = [
  ["Can an agent running alone add time?", "No. Agent runtime is shown separately and never added. The rule counts prompts you typed, replies you had in front of you while at the computer, your own editing, and terminal and testing time. Typing and reading are estimates from word counts, and being at the computer does not prove attention."],
  ["Does it know I was really working?", "No. It can show that input happened, that agents ran and that files changed. It cannot tell whether the time was well spent."],
  ["What can’t it tell?", "Whether you were thinking, learned anything, or did good work. A nudge of the mouse counts as input just like typing. It cannot see whether you read a reply, and a gap with nothing logged could be lunch or paper."],
  ["Does it use AI to judge my work?", "No. There is no model in the tracker. It records events and applies a written rule."],
  ["Can I install it?", "See the install guide for Windows, macOS, and Linux commands and current signed-release availability. You can also build from source with Rust."],
  ["Is it free?", "Yes. It is licensed AGPL-3.0, and it is still early."],
  ["Is Parallax an official Hack Club product?", "No. Parallax is an independent project."],
];

export default function Questions() {
  return (
    <section id="faq" className="border-t border-line py-[clamp(64px,8vw,104px)]">
      <div className={wrap}>
        <div className="mx-auto max-w-[820px]">
          <h2 className={`${h2} text-center`}>Questions</h2>
          <div className="mt-8 border-t border-line">
            {items.map(([question, answer], i) => (
              <details key={question} className="group border-b border-line" open={i === 0}>
                <summary className="flex cursor-pointer list-none items-center justify-between gap-4 py-5 text-[18px] font-semibold tracking-[-.012em] [&::-webkit-details-marker]:hidden">
                  {question}
                  <span aria-hidden="true" className="flex-none font-mono text-[22px] leading-none font-normal text-subtle group-open:rotate-45">+</span>
                </summary>
                <p className="max-w-[66ch] pb-6 text-dim">{answer}</p>
              </details>
            ))}
          </div>
          <p className="mt-6 text-center text-dim">
            Not answered here? <a className="font-semibold text-ink underline underline-offset-[5px]" href={`${REPO}/issues`}>Ask on GitHub</a>
          </p>
        </div>
      </div>
    </section>
  );
}
