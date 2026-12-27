// Saved replies: type /name and a space, and the words take its place. The idea is loadout's reviewMacros; see NOTICE.md.
import type { Reply } from "../types";

export const slug = (name: string) => name.trim().toLowerCase().replace(/\s+/g, "-");

/** The text with the "/name " just before the caret replaced, or null when there is none to replace. */
export function expandReply(value: string, caret: number, replies: Reply[], max = 4000): { value: string; caret: number } | null {
  const found = value.slice(0, caret).match(/(^|\s)\/([^\s/]+)[ \t]$/);
  if (!found) return null;
  const reply = replies.find((r) => slug(r.name) === found[2].toLowerCase());
  if (!reply) return null;
  const start = caret - found[2].length - 2;
  const next = value.slice(0, start) + reply.text + value.slice(caret);
  // Never insert words that would be cut off on sending.
  return next.length > max ? null : { value: next, caret: start + reply.text.length };
}

/** A chip adds the reply after what is already there. */
export function appendReply(value: string, reply: Reply, max = 4000): string {
  const next = value.trim() ? `${value.trimEnd()}\n\n${reply.text}` : reply.text;
  return next.length > max ? value : next;
}
