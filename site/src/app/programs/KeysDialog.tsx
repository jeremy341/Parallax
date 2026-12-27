import type { Ref } from "react";
import { Button } from "../ui/Button";

const KEYS = [
  ["n", "Next submission"], ["Ctrl or ⌘ + Enter", "Go to confirm the decision"], ["?", "This list"],
  ["c", "Start reviewing"], ["1 2 3", "Approve, ask for changes, do not accept"], ["d", "Go to the decision"],
  ["j / k", "Next or previous check"], ["x", "Leave out, or put back, a stretch of the open check"],
];

export function KeysDialog({ ref }: { ref: Ref<HTMLDialogElement> }) {
  return (
    <dialog ref={ref} className="rf-dialog" aria-labelledby="keys-title">
      <h2 id="keys-title" className="ui-widget-title">Keys</h2>
      <dl className="rf-keys">
        {KEYS.map(([key, what]) => <div key={key}><dt><kbd>{key}</kbd></dt><dd>{what}</dd></div>)}
      </dl>
      <form method="dialog"><Button type="submit">Close</Button></form>
    </dialog>
  );
}
