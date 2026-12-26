// The questions are the display type: nothing else on this field.
import { REPO, wrap } from "../ui";

const items = [
  ["Can an agent running alone add time?", "No. Agent time sits beside yours and is never added."],
  ["Does it know I was really working?", "No. It sees input, agent runs and changed files, not whether the time was well spent."],
  ["What can’t it tell?", "What you thought or learned, whether you read a reply, or what a quiet gap was."],
  ["Does it use AI to judge my work?", "No. The tracker has no model, only a written rule."],
  ["Can I install it?", "Yes. The install guide has Windows, macOS and Linux commands, or build it from source."],
  ["Is it free?", "Yes. AGPL-3.0, and still early."],
  ["Is Parallax an official Hack Club product?", "No. It is an independent project."],
];

export default function Questions() {
  return (
    <section id="faq" className="faq">
      <div className={wrap}>
        <h2 className="faq-title">Questions</h2>
        {items.map(([question, answer]) => (
          <details key={question}>
            <summary>
              {question}
              <span aria-hidden="true" />
            </summary>
            <p>{answer}</p>
          </details>
        ))}
        <p className="faq-more">
          Not answered here? <a href={`${REPO}/issues`}>Ask on GitHub</a>
        </p>
      </div>
    </section>
  );
}
