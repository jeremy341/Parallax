// The review form's questions: what the editor allows before it is sent. The server checks again.
import type { Field } from "./types";

export const MOST_FIELDS = 20;
export const KIND_LABEL: Record<Field["kind"], string> = { checkbox: "Tick box", text: "Text", number: "Number", select: "Choice" };

export const blankField = (): Field => ({ id: "", label: "", help: "", kind: "checkbox", options: [], required: false, archived: false });

export function move<T>(list: T[], at: number, by: -1 | 1): T[] {
  const to = at + by;
  if (to < 0 || to >= list.length) return list;
  const next = [...list];
  [next[at], next[to]] = [next[to], next[at]];
  return next;
}

/** One option a line, without empty lines. */
export const parseOptions = (text: string) => text.split("\n").map((o) => o.trim()).filter(Boolean);

/** What to send: trimmed, options only on a choice, nothing archived. */
export const cleanFields = (list: Field[]): Field[] =>
  list.filter((f) => !f.archived).map((f) => ({ ...f, label: f.label.trim(), help: f.help.trim(), options: f.kind === "select" ? f.options.map((o) => o.trim()).filter(Boolean) : [] }));

/** The first thing that stops a save, in words, or null. */
export function fieldsProblem(list: Field[]): string | null {
  const fields = cleanFields(list);
  if (fields.length > MOST_FIELDS) return `At most ${MOST_FIELDS} questions.`;
  const seen = new Set<string>();
  for (const [i, f] of fields.entries()) {
    const name = f.label || `Question ${i + 1}`;
    if (!f.label) return `${name} needs a label.`;
    if (seen.has(f.label.toLowerCase())) return `Two questions are called "${f.label}".`;
    seen.add(f.label.toLowerCase());
    if (f.kind === "select") {
      if (f.options.length < 2) return `"${name}" needs at least two options.`;
      if (f.options.length > 20) return `"${name}" has more than 20 options.`;
      if (f.options.some((o) => o.length > 100)) return `An option of "${name}" is longer than 100 characters.`;
      if (new Set(f.options).size !== f.options.length) return `"${name}" has the same option twice.`;
    }
  }
  return null;
}
