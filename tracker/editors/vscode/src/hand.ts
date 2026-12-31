// Tells lines a person typed from every other change, as far as VS Code's API allows. Unsure means not by hand.
// A change counts as typed only when it is small, happens at the cursor of the editor in front, and VS Code then reports
// that the keyboard moved the cursor. VS Code gives Backspace and the other delete commands no such kind, so a removal
// counts only when it is a key's worth beside the cursor, or exactly what the person had selected, and the cursor lands
// where it was. Nothing here keeps any text.

export interface Pos { line: number; character: number }
export interface Range { start: Pos; end: Pos }
export interface Change { range: Range; rangeLength: number; text: string }

export interface ChangeContext {
  focused: boolean;
  /** The changed document is the one in the editor in front. */
  active: boolean;
  undoOrRedo: boolean;
  /** Where the cursors were before this change. */
  selections: Range[];
  /** The person put them there, with the mouse or the keyboard. */
  chosen: boolean;
}

/** How long the keyboard's cursor move may take to arrive after its change. */
export const PAIR_MS = 500;
/** More accepted keystrokes than this in a second is a program. */
const MAX_PER_SECOND = 30;
/** The most one Backspace or Delete takes: a level of indentation, a bracket pair or a line break. */
const MAX_KEY_DELETE = 8;
const PAIRS = ['()', '[]', '{}', '""', "''", '``'];

const same = (a: Pos, b: Pos) => a.line === b.line && a.character === b.character;
const before = (a: Pos, b: Pos) => a.line < b.line || (a.line === b.line && a.character <= b.character);
const empty = (r: Range) => same(r.start, r.end);

/** One key's worth of text: a character, a bracket or quote pair, Enter with its indentation, or Tab. */
export function typedText(text: string): boolean {
  return [...text].length === 1 || PAIRS.includes(text) || /^\r?\n[ \t]*(\r?\n[ \t]*)?$/.test(text) || /^[ \t]{1,8}$/.test(text);
}

function atCursor(c: Change, { selections, chosen }: ChangeContext): boolean {
  const { start, end } = c.range;
  return selections.some((s) => {
    // Typing over or deleting what was selected, of any size.
    if (same(start, s.start) && same(end, s.end)) return empty(s) || chosen;
    if (!empty(s)) return false;
    const cursor = s.start;
    if (c.text === '') return before(start, cursor) && before(cursor, end) && end.line - start.line <= 1 && c.rangeLength <= MAX_KEY_DELETE;
    // Enter trimming trailing blanks, or a closing bracket pulling its line back.
    return same(end, cursor) && start.line === cursor.line && c.rangeLength <= 20;
  });
}

/** Whether a change event has the shape of one keystroke at every cursor it touched. */
export function looksTyped(changes: readonly Change[], ctx: ChangeContext): boolean {
  if (!ctx.focused || !ctx.active || ctx.undoOrRedo) return false;
  if (changes.length === 0 || changes.length > ctx.selections.length) return false;
  const text = changes[0].text;
  return changes.every((c) => c.text === text && (text === '' ? c.rangeLength > 0 : typedText(text)) && atCursor(c, ctx));
}

/** The lines changed since the last save, by hand and otherwise. */
export class Tally {
  private hand = new Set<number>();
  private other = new Set<number>();
  private handRemoved = 0;
  private otherRemoved = 0;

  /** `changes` in the order VS Code gives them: last in the document first, so each leaves the earlier ones in place. */
  apply(changes: readonly Change[], byHand: boolean): void {
    for (const c of changes) {
      const from = c.range.start.line;
      const to = c.range.end.line;
      const added = c.text.split('\n').length - 1;
      const removed = to - from;
      const shift = (set: Set<number>) =>
        new Set([...set].map((line) => (line > to ? line + added - removed : line > from ? Math.min(line, from + added) : line)));
      this.hand = shift(this.hand);
      this.other = shift(this.other);
      if (byHand) this.handRemoved += Math.max(0, removed - added);
      else this.otherRemoved += Math.max(0, removed - added);
      const wholeLines = c.text === '' && removed > 0 && c.range.start.character === 0 && c.range.end.character === 0;
      if (wholeLines) continue;
      const mark = byHand ? this.hand : this.other;
      for (let line = from; line <= from + added; line++) mark.add(line);
    }
  }

  take(): { human: number; other: number } {
    const counts = { human: this.hand.size + this.handRemoved, other: this.other.size + this.otherRemoved };
    this.clear();
    return counts;
  }

  clear(): void {
    this.hand.clear();
    this.other.clear();
    this.handRemoved = 0;
    this.otherRemoved = 0;
  }
}

interface Doc {
  tally: Tally;
  pending?: { changes: readonly Change[]; at: number };
  saving: boolean;
}

/** Pairs each change with the cursor move that follows it, per document. */
export class Hands {
  private docs = new Map<string, Doc>();
  private typed: number[] = [];

  private doc(key: string): Doc {
    let doc = this.docs.get(key);
    if (!doc) this.docs.set(key, (doc = { tally: new Tally(), saving: false }));
    return doc;
  }

  private settle(doc: Doc, byHand: boolean): void {
    if (doc.pending) doc.tally.apply(doc.pending.changes, byHand);
    doc.pending = undefined;
  }

  change(key: string, changes: readonly Change[], ctx: ChangeContext, now: number): void {
    if (changes.length === 0) return;
    const doc = this.doc(key);
    this.settle(doc, false);
    if (!doc.saving && looksTyped(changes, ctx)) doc.pending = { changes, at: now };
    else doc.tally.apply(changes, false);
  }

  /** The cursors moved, to `to`. */
  selection(key: string, byKeyboard: boolean, to: readonly Pos[], now: number): void {
    const doc = this.docs.get(key);
    if (!doc?.pending) return;
    this.typed = this.typed.filter((t) => now - t < 1000);
    const moved = doc.pending.changes.every((c) => (c.text === '' ? to.some((p) => same(p, c.range.start)) : byKeyboard));
    const byHand = moved && now - doc.pending.at <= PAIR_MS && this.typed.length < MAX_PER_SECOND;
    if (byHand) this.typed.push(now);
    this.settle(doc, byHand);
  }

  /** From here until the save, changes are the editor's own (format on save, fix on save). */
  willSave(key: string): void {
    const doc = this.doc(key);
    this.settle(doc, false);
    doc.saving = true;
  }

  saved(key: string): { human: number; other: number } {
    const doc = this.doc(key);
    this.settle(doc, false);
    doc.saving = false;
    return doc.tally.take();
  }

  /** Back to what is on disk (reverted, reloaded, all undone): nothing of it is left to save. */
  reset(key: string): void {
    const doc = this.docs.get(key);
    if (!doc) return;
    doc.pending = undefined;
    doc.tally.clear();
  }

  close(key: string): void {
    this.docs.delete(key);
  }
}
