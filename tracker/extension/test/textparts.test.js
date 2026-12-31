import assert from 'node:assert/strict';
import { test } from 'node:test';
import '../src/textparts.js';

const { wordsIn, cut, shown, keyOf } = globalThis.parallaxParts;

test('words are counted as runs of letters and digits', () => {
  assert.equal(wordsIn("Returns the value's length, or `None`."), 6);
  assert.equal(wordsIn(' -> () {} '), 0);
});

test('an element is cut into parts of about fifty words, counted in fives, never more than there are', () => {
  assert.deepEqual(cut(0), { parts: 0, words: 0 });
  assert.deepEqual(cut(4), { parts: 0, words: 0 });
  assert.deepEqual(cut(5), { parts: 1, words: 5 });
  assert.deepEqual(cut(14), { parts: 1, words: 10 });
  assert.deepEqual(cut(47), { parts: 1, words: 45 });
  assert.deepEqual(cut(74), { parts: 1, words: 70 });
  for (let words = 0; words < 2000; words++) {
    const got = cut(words);
    assert.ok(got.parts * got.words <= words, `never more than the ${words} words there are`);
  }
  assert.deepEqual(cut(200), { parts: 4, words: 50 });
  assert.deepEqual(cut(230), { parts: 5, words: 45 });
});

test('a part is on screen when at least half of its height is', () => {
  assert.deepEqual(shown(0, 400, 4, 800), [0, 1, 2, 3]);
  assert.deepEqual(shown(-150, 400, 4, 800), [1, 2, 3]);
  assert.deepEqual(shown(-151, 400, 4, 800), [2, 3]);
  assert.deepEqual(shown(750, 400, 4, 800), [0]);
  assert.deepEqual(shown(751, 400, 4, 800), []);
  assert.deepEqual(shown(-10_000, 20_000, 100, 800), [50, 51, 52, 53]);
  assert.deepEqual(shown(10, 0, 1, 800), [], 'what is not laid out is not on screen');
});

test('a key is 16 hex digits of the salt, the address without its fragment and the part', async () => {
  const key = await keyOf('salt', 'https://docs.rs/serde/#top', 3);
  assert.match(key, /^[0-9a-f]{16}$/);
  assert.equal(key, await keyOf('salt', 'https://docs.rs/serde/', 3));
  for (const other of [keyOf('other', 'https://docs.rs/serde/', 3), keyOf('salt', 'https://docs.rs/tokio/', 3), keyOf('salt', 'https://docs.rs/serde/', 4)]) {
    assert.notEqual(key, await other);
  }
});
