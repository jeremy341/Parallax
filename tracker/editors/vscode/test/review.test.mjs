import assert from 'node:assert/strict';
import test from 'node:test';
import { hunks, Stretch, MAX_GAP_MS } from '../out/review.js';

const lines = (s) => s.split('');

test('the changed runs between two sides', () => {
  assert.deepEqual(hunks(lines('abcdef'), lines('abcdef')), []);
  assert.deepEqual(hunks(lines('abcdef'), lines('abXYdef')), [{ at: 2, added: 2, removed: 1 }]);
  assert.deepEqual(hunks(lines('abcdef'), lines('abef')), [{ at: 2, added: 0, removed: 2 }]);
  assert.deepEqual(hunks(lines(''), lines('ab')), [{ at: 0, added: 2, removed: 0 }]);
  assert.deepEqual(hunks(lines('abcdefgh'), lines('aXcdefYh')), [{ at: 1, added: 1, removed: 1 }, { at: 6, added: 1, removed: 1 }]);
});

test('applying the runs to one side gives the other', () => {
  let seed = 7;
  const next = (n) => (seed = (seed * 1103515245 + 12345) % 2 ** 31) % n;
  for (let round = 0; round < 500; round++) {
    const make = () => Array.from({ length: next(25) }, () => 'abcd'[next(4)]);
    const [a, b] = [make(), make()];
    const out = [...a];
    let shift = 0;
    for (const h of hunks(a, b)) {
      out.splice(h.at, h.removed, ...b.slice(h.at, h.at + h.added));
      shift += h.added - h.removed;
    }
    assert.deepEqual(out, b, `${a.join('')} -> ${b.join('')}`);
    assert.equal(shift, b.length - a.length);
  }
});

test('a diff scrolled through reports its seconds and the changed lines that came on screen', () => {
  const changes = [{ at: 5, added: 3, removed: 0 }, { at: 100, added: 2, removed: 4 }, { at: 500, added: 9, removed: 0 }];
  const s = new Stretch(0);
  s.show([[0, 30]]);
  s.move(10_000);
  s.show([[90, 120]]);
  s.move(20_000);
  assert.deepEqual(s.end(30_000, changes), { seconds: 30, lines: 3 + 2 + 4 });
});

test('nothing moved, or only a glance, is nothing to report; an idle gap counts a minute at most', () => {
  const still = new Stretch(0);
  still.show([[0, 30]]);
  assert.equal(still.end(600_000, []), undefined);
  const glance = new Stretch(0);
  glance.move(2000);
  assert.equal(glance.end(3000, []), undefined);
  const opening = new Stretch(0);
  opening.move(500);
  assert.equal(opening.end(30_000, []), undefined, 'the diff scrolling itself as it opens');
  const left = new Stretch(0);
  left.move(2000);
  assert.equal(left.end(3_600_000, []).seconds, (MAX_GAP_MS + 2000) / 1000);
});
