// The program's saved replies, in a small menu under the message.
import { useRef, type KeyboardEvent } from "react";
import type { Reply } from "./types";

export function Replies({ replies, insert }: { replies: Reply[]; insert: (reply: Reply) => void }) {
  const menu = useRef<HTMLDetailsElement>(null);
  const close = () => {
    if (menu.current) menu.current.open = false;
    menu.current?.querySelector("summary")?.focus();
  };
  const escape = (event: KeyboardEvent) => { if (event.key === "Escape") close(); };
  return (
    <details className="disclosure rf-replies" ref={menu} onKeyDown={escape}>
      <summary>Insert a saved reply</summary>
      <div>
        {replies.map((reply) => (
          <button key={reply.name} type="button" className="ui-option" onClick={() => { insert(reply); close(); }}>{reply.name}</button>
        ))}
      </div>
    </details>
  );
}
