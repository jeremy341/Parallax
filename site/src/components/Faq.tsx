import { REPO, band, h2, wrap } from "./ui";

const items = [
  ["Can I install it?", "Not with an installer yet. You can build it from source with Rust. This copy has been compiled on Windows, but it has not been run end to end."],
  ["Is it free?", "Yes. It is licensed AGPL-3.0."],
  ["Does it use AI to judge my work?", "No. There is no model in the tracker. It records events and applies a written rule."],
  ["Does it know I was really working?", "No. It can show that input happened, that agents ran and that files changed. It cannot tell whether the time was well spent."],
  ["Can an agent running alone add time?", "No. In the current rule an agent turn never adds time. Time comes from your input and the window in front of you, plus short gaps joined between them. A mouse nudge counts as input, though, so it does not prove you were paying attention."],
  ["Where did the code come from?", "The tracker is built on Kairos, which is also AGPL-3.0. Parallax is not an official Hack Club product."],
];

export default function Faq() {
  return (
    <section id="faq" className={`${band} !pt-0 bg-black`}>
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
