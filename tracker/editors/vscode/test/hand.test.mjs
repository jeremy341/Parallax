import assert from 'node:assert/strict';
import test from 'node:test';
import { Hands, looksTyped, typedText, PAIR_MS } from '../out/hand.js';

const at = (line, character) => ({ line, character });
const range = (a, b = a) => ({ start: a, end: b });
const insert = (pos, text) => ({ range: range(pos), rangeLength: 0, text });
const remove = (a, b, length) => ({ range: range(a, b), rangeLength: length, text: '' });
const ctx = (cursor, over = {}) => ({ focused: true, active: true, undoOrRedo: false, selections: [range(cursor)], chosen: true, ...over });

/** One keystroke at `pos` as the editor reports it: the change, then the keyboard moving the cursor. */
function key(hands, pos, text, now = 0, over = {}) {
  hands.change('a', [insert(pos, text)], ctx(pos, over), now);
  hands.selection('a', true, [pos], now + 1);
}

test('a key is a character, a pair, Enter or Tab, and nothing longer', () => {
  for (const text of ['a', ' ', 'é', '😀', '()', '""', '\n', '\n    ', '\r\n\t', '\n    \n', '    ']) assert.ok(typedText(text), JSON.stringify(text));
  for (const text of ['ab', 'function', 'a\n', '\nfoo', '}\n', '          ']) assert.ok(!typedText(text), JSON.stringify(text));
});

test('typing counts the lines it touched, not the lines it added', () => {
  const hands = new Hands();
  key(hands, at(4, 0), 'x');
  key(hands, at(4, 1), 'y', 100);
  assert.deepEqual(hands.saved('a'), { human: 1, other: 0 });
  key(hands, at(4, 2), '\n', 200);
  key(hands, at(5, 0), 'z', 300);
  assert.deepEqual(hands.saved('a'), { human: 2, other: 0 });
});

test('anything a program could have done is not by hand', () => {
  const cursor = at(3, 0);
  const paste = [insert(cursor, 'const a = 1;\nconst b = 2;\n')];
  assert.ok(!looksTyped(paste, ctx(cursor)));
  assert.ok(!looksTyped([insert(cursor, 'completion')], ctx(cursor)));
  assert.ok(!looksTyped([insert(at(9, 0), 'x')], ctx(cursor)), 'away from the cursor');
  assert.ok(!looksTyped([insert(cursor, 'x')], ctx(cursor, { focused: false })));
  assert.ok(!looksTyped([insert(cursor, 'x')], ctx(cursor, { active: false })));
  assert.ok(!looksTyped([insert(cursor, 'x')], ctx(cursor, { undoOrRedo: true })));
  assert.ok(!looksTyped([insert(at(8, 0), 'n'), insert(cursor, 'n')], ctx(cursor)), 'a rename in two places with one cursor');
  assert.ok(!looksTyped([remove(at(0, 0), at(30, 0), 900)], ctx(cursor)), 'a large removal nobody selected');
});

test('deleting by hand counts, selected or beside the cursor', () => {
  assert.ok(looksTyped([remove(at(3, 4), at(3, 5), 1)], ctx(at(3, 5))), 'backspace');
  assert.ok(!looksTyped([remove(at(3, 0), at(4, 0), 20)], ctx(at(3, 7))), 'a whole line nobody selected');
  assert.ok(!looksTyped([remove(at(3, 0), at(30, 0), 900)], ctx(at(3, 0), { selections: [range(at(3, 0), at(30, 0))], chosen: false })), 'a program’s selection');
  assert.ok(looksTyped([remove(at(3, 0), at(30, 0), 900)], ctx(at(3, 0), { selections: [range(at(3, 0), at(30, 0))] })), 'selected');
  const hands = new Hands();
  // No keyboard kind comes with a delete command; the cursor landing where the text was is what there is.
  hands.change('a', [remove(at(3, 0), at(9, 0), 90)], ctx(at(3, 0), { selections: [range(at(3, 0), at(9, 0))] }), 0);
  hands.selection('a', false, [at(3, 0)], 1);
  assert.deepEqual(hands.saved('a'), { human: 6, other: 0 });
  hands.change('a', [remove(at(3, 4), at(3, 5), 1)], ctx(at(3, 5)), 0);
  hands.selection('a', false, [at(3, 4)], 1);
  assert.deepEqual(hands.saved('a'), { human: 1, other: 0 });
});

test('without the keyboard moving the cursor in time, a change is not by hand', () => {
  const to = [at(0, 1)];
  for (const settle of [(h) => h.selection('a', false, to, 1), (h) => h.selection('a', true, to, PAIR_MS + 1), () => {}]) {
    const hands = new Hands();
    hands.change('a', [insert(at(0, 0), 'x')], ctx(at(0, 0)), 0);
    settle(hands);
    assert.deepEqual(hands.saved('a'), { human: 0, other: 1 });
  }
});

test('typed and other lines in one save are told apart', () => {
  const hands = new Hands();
  key(hands, at(0, 0), 'x');
  hands.change('a', [insert(at(5, 0), 'a\nb\nc\n')], ctx(at(0, 1)), 10);
  assert.deepEqual(hands.saved('a'), { human: 1, other: 4 });
});

test('format on save is the editor’s own change, and keeps what was typed', () => {
  const hands = new Hands();
  key(hands, at(0, 0), 'x');
  hands.willSave('a');
  hands.change('a', [insert(at(0, 1), ';')], ctx(at(0, 1)), 10);
  hands.selection('a', true, [at(0, 2)], 11);
  assert.deepEqual(hands.saved('a'), { human: 1, other: 1 });
});

test('a reload, revert or undo back to the file on disk leaves nothing typed', () => {
  const hands = new Hands();
  key(hands, at(0, 0), 'x');
  hands.change('a', [insert(at(0, 0), 'from git\n')], ctx(at(0, 1)), 10);
  hands.reset('a');
  assert.deepEqual(hands.saved('a'), { human: 0, other: 0 });
});

test('a stream of single characters faster than hands is not by hand', () => {
  const hands = new Hands();
  for (let i = 0; i < 100; i++) key(hands, at(i, 0), 'x', i);
  const { human, other } = hands.saved('a');
  assert.equal(human, 30);
  assert.equal(other, 70);
});
