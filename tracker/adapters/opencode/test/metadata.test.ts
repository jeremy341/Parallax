import assert from 'node:assert/strict';
import { test } from 'node:test';
import { projectOpenCodeMetadata } from '../src/metadata.ts';
import { snapshotParallaxPayload } from '../src/snapshot.ts';

test('project only allowlisted metadata and discard secret content before buffering', () => {
  const event = {
    type: 'turn.end', sessionId: 'session', actor: 'agent',
    model: 'model-test', observedAtMs: 12345,
    prompt: 'PRIVATE TOKEN ABC123', output: { text: 'SECRET ANSWER' },
    messages: ['PRIVATE'], apiKey: 'SECRET',
  };
  const projected = projectOpenCodeMetadata(event);
  assert.equal(projected?.eventType, 'turn.end');
  assert.equal(projected?.model, 'model-test');
  assert.ok(!JSON.stringify(projected).includes('PRIVATE'));
  assert.ok(!JSON.stringify(projected).includes('SECRET'));
});

test('unknown events and accessors are never inspected', () => {
  assert.equal(projectOpenCodeMetadata({ type: 'prompt.raw', content: 'private' }), undefined);
  const x = { get type() { throw new Error('must not execute'); } };
  assert.equal(projectOpenCodeMetadata(x), undefined);
});

test('bounded snapshot rejects accessors, cycles, and oversized objects', () => {
  const accessor = Object.defineProperty({}, 'secret', { get() { throw new Error('getter'); }, enumerable: true });
  assert.throws(() => snapshotParallaxPayload(accessor), /accessor/);
  const cycle: Record<string, unknown> = {};
  cycle.loop = cycle;
  assert.throws(() => snapshotParallaxPayload(cycle), /cyclic/);
  assert.throws(() => snapshotParallaxPayload({ huge: 'x'.repeat(300_000) }), /large/);
});

test('bounded snapshot rejects values JSON cannot represent', () => {
  for (const value of [undefined, NaN, Infinity, -Infinity, { value: undefined }, [undefined]]) {
    assert.throws(() => snapshotParallaxPayload(value), /not JSON/);
  }
});

test('unsupported origin is explicit unknown', () => {
  const projected = projectOpenCodeMetadata({ type: 'tool.end', actor: 'unverified' });
  assert.equal(projected?.actor, 'unknown');
  assert.equal(projected?.completeness, 'partial');
});
