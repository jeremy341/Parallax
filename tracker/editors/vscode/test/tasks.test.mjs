import assert from 'node:assert/strict';
import test from 'node:test';
import { exitOf, toolOf } from '../out/tasks.js';

test('a task is what its group says, else what its name plainly says', () => {
  assert.equal(toolOf('test', 'anything'), 'test');
  for (const [name, tool] of [['test', 'test'], ['run tests', 'test'], ['test:unit', 'test'], ['build', 'build'], ['tsc: compile', 'build'], ['lint', 'lint'], ['deploy', 'other'], ['contest', 'other']]) {
    assert.equal(toolOf(undefined, name), tool, name);
  }
});

test('how it ended', () => {
  assert.deepEqual([exitOf(0), exitOf(2), exitOf(undefined)], ['ok', 'failed', 'stopped']);
});
