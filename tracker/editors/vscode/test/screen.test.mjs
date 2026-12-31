import assert from 'node:assert/strict';
import test from 'node:test';
import { Touched } from '../out/hand.js';
import { blocksOnScreen, Reporter, wordsIn, GAP_MS, MAX_BLOCKS, MAX_WORDS, QUIET_MS } from '../out/screen.js';

const at = (line, character) => ({ line, character });
const change = (from, to, text, fromChar = 0, toChar = 0) => ({ range: { start: at(from, fromChar), end: at(to, toChar) }, rangeLength: 1, text });
const two = () => 'two words';
const none = () => false;

test('words are runs of letters, digits and underscores', () => {
  assert.equal(wordsIn('const a_b = foo.bar(12);'), 5);
  assert.equal(wordsIn('  }); // ->  '), 0);
  assert.equal(wordsIn("don't stop, café"), 3);
  assert.equal(wordsIn('x '.repeat(100_000)), 2000, 'a very long line is counted up to a length');
});

test('a block is on screen when at least half of its lines are', () => {
  assert.deepEqual(blocksOnScreen(100, [[5, 14]], two, none), [{ at: 0, words: 20 }, { at: 1, words: 20 }]);
  assert.deepEqual(blocksOnScreen(100, [[6, 13]], two, none), []);
  assert.deepEqual(blocksOnScreen(23, [[20, 21]], two, none), [{ at: 2, words: 6 }], 'a last block of three lines needs two');
  assert.deepEqual(blocksOnScreen(23, [[22, 22]], two, none), []);
  assert.deepEqual(blocksOnScreen(100, [], two, none), []);
});

test('folded lines are not visible', () => {
  assert.deepEqual(blocksOnScreen(100, [[0, 2], [40, 49]], two, none), [{ at: 4, words: 20 }]);
  assert.deepEqual(blocksOnScreen(100, [[0, 2], [7, 9]], two, none), [{ at: 0, words: 20 }], 'two pieces of one block add up');
});

test('words and blocks are capped, and a block without words is left out', () => {
  assert.equal(blocksOnScreen(10, [[0, 9]], () => 'w '.repeat(500), none)[0].words, MAX_WORDS);
  assert.equal(blocksOnScreen(2000, [[0, 1999]], two, none).length, MAX_BLOCKS);
  assert.deepEqual(blocksOnScreen(10, [[0, 9]], () => '});', none), []);
});

test('a block with a changed line is left out, wherever in it the line is', () => {
  const touched = new Touched();
  touched.change('a', [change(19, 19, 'x')]);
  const shown = blocksOnScreen(100, [[0, 29]], two, (line) => touched.has('a', line));
  assert.deepEqual(shown.map((b) => b.at), [0, 2]);
  assert.ok(!touched.has('b', 19));
});

test('changed lines move with the text around them', () => {
  const touched = new Touched();
  touched.change('a', [change(20, 20, 'x')]);
  touched.change('a', [change(0, 0, 'one\ntwo\nthree\n')]);
  assert.ok(touched.has('a', 23) && !touched.has('a', 20));
  assert.ok(touched.has('a', 0) && touched.has('a', 3));
  touched.change('a', [change(0, 10, '')]);
  assert.ok(touched.has('a', 13) && !touched.has('a', 23), 'whole lines removed leave no mark of their own');
});

test('several changes at once are taken last first, as VS Code gives them', () => {
  const touched = new Touched();
  touched.change('a', [change(50, 50, 'y'), change(10, 10, 'a\nb\n')]);
  assert.deepEqual([10, 11, 12, 52, 50].map((l) => touched.has('a', l)), [true, true, true, true, false]);
});

test('a file written while closed is left out whole', () => {
  const touched = new Touched();
  touched.all('a');
  assert.deepEqual(blocksOnScreen(100, [[0, 99]], two, (line) => touched.has('a', line)), []);
});

const full = (at) => ({ event: 'text', editor: 'vscode', folder: '/p', file: '/p/a', blocks: [{ at, words: 9 }] });
const empty = { event: 'text', editor: 'vscode', folder: null, file: null, blocks: [] };
const settle = () => new Promise(setImmediate);

function reporter(t, ok = () => true) {
  t.mock.timers.enable({ apis: ['setTimeout', 'Date'] });
  const sent = [];
  const state = { report: full(0) };
  const r = new Reporter(() => state.report, async (report) => (sent.push(report), ok()));
  return { r, sent, state };
}

test('a report goes after a quiet second, and only when the set changed', async (t) => {
  const { r, sent, state } = reporter(t);
  r.soon();
  t.mock.timers.tick(QUIET_MS - 1);
  r.soon();
  t.mock.timers.tick(QUIET_MS - 1);
  await settle();
  assert.equal(sent.length, 0, 'still moving');
  t.mock.timers.tick(1);
  await settle();
  assert.deepEqual(sent, [full(0)]);
  r.soon();
  t.mock.timers.tick(QUIET_MS);
  await settle();
  assert.equal(sent.length, 1);
  state.report = full(1);
  r.soon();
  t.mock.timers.tick(QUIET_MS);
  await settle();
  assert.equal(sent.length, 2);
});

test('leaving is said at once, after what was before it, and coming back says the text again', async (t) => {
  const { r, sent, state } = reporter(t);
  r.now();
  state.report = empty;
  r.soon();
  r.now();
  state.report = full(0);
  r.soon();
  t.mock.timers.tick(GAP_MS);
  await settle();
  await settle();
  assert.deepEqual(sent, [full(0), empty, full(0)]);
});

test('a window that never showed text says nothing when left', async (t) => {
  const { r, sent, state } = reporter(t);
  state.report = empty;
  r.now();
  await r.stop();
  assert.deepEqual(sent, []);
});

test('stopping takes the text back', async (t) => {
  const { r, sent } = reporter(t);
  r.now();
  await r.stop();
  assert.deepEqual(sent, [full(0), empty]);
});

test('a report that did not arrive is sent again at the next chance', async (t) => {
  let up = false;
  const { r, sent, state } = reporter(t, () => up);
  r.now();
  await settle();
  up = true;
  t.mock.timers.tick(GAP_MS);
  r.now();
  await settle();
  assert.equal(sent.length, 2);
  up = false;
  state.report = empty;
  r.now();
  await settle();
  r.now();
  await settle();
  assert.equal(sent.length, 4, 'a lost "nothing in front" too');
});

test('changed blocks go at most every two seconds, and the last set always goes', async (t) => {
  const { r, sent, state } = reporter(t);
  for (let i = 0; i < 40; i++) {
    state.report = full(i);
    r.now();
    t.mock.timers.tick(100);
    await settle();
  }
  t.mock.timers.tick(GAP_MS);
  await settle();
  assert.equal(sent.length, 3);
  assert.deepEqual(sent.at(-1), full(39));
});

test('leaving does not wait for the gap', async (t) => {
  const { r, sent, state } = reporter(t);
  r.now();
  state.report = empty;
  r.now();
  await settle();
  await settle();
  assert.deepEqual(sent, [full(0), empty]);
});

test('the set on screen is said again, and nothing is when no text is in front', async (t) => {
  const { r, sent, state } = reporter(t);
  r.now();
  t.mock.timers.tick(30_000);
  r.again();
  await settle();
  await settle();
  assert.deepEqual(sent, [full(0), full(0)]);
  state.report = empty;
  r.now();
  r.again();
  await settle();
  await settle();
  assert.deepEqual(sent, [full(0), full(0), empty]);
});

test('no line of the file is in what is sent', () => {
  const report = blocksOnScreen(10, [[0, 9]], () => 'password hunter2', none);
  assert.ok(!JSON.stringify(report).includes('hunter'));
});
