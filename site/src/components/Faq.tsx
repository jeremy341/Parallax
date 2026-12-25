import { REPO, band, h2, wrap } from "./ui";

const items = [
  ["Can I install it?", "See the install guide for Windows, macOS, and Linux commands and current signed-release availability. You can also build from source with Rust."],
  ["Is it free?", "Yes. It is licensed AGPL-3.0."],
  ["Does it use AI to judge my work?", "No. There is no model in the tracker. It records events and applies a written rule."],
  ["Does it know I was really working?", "No. It can show that input happened, that agents ran and that files changed. It cannot tell whether the time was well spent."],
  ["Can an agent running alone add time?", "No. Agent runtime is shown separately and never added. The rule counts prompts you typed, replies you had in front of you while at the computer, your own editing, and terminal and testing time. Typing and reading are estimates from word counts, and being at the computer does not prove attention."],
  ["Is Parallax an official Hack Club product?", "No. Parallax is an independent project."],
];

export default function Faq() {
  return (
    <section id="faq" className={`${band} !pt-0 bg-canvas`}>
      <div className={`${wrap} grid grid-cols-[minmax(0,2fr)_minmax(0,3fr)] gap-12 border-t border-line !pt-[clamp(64px,8vw,112px)] max-[861px]:grid-cols-1`}>
        <div>
          <h2 className={h2}>Questions</h2>
          <p className="mt-3.5 text-dim">Not answered here? Ask on GitHub.</p>
          <a className="mt-[18px] inline-block font-semibold underline underline-offset-[5px]" href={`${REPO}/issues`}>
            Ask a question <span aria-hidden="true">→</span>
          </a>
        </div>
        <dl>
          {items.map(([question, answer]) => (
            <div key={question} className="border-b border-line py-[22px] first:pt-1.5">
              <dt className="text-[19px] font-bold tracking-[-.015em]">{question}</dt>
              <dd className="mt-2 max-w-[62ch] text-dim">{answer}</dd>
            </div>
          ))}
        </dl>
      </div>
    </section>
  );
}
