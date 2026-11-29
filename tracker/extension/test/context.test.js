import assert from 'node:assert/strict';
import { test } from 'node:test';
import { classify } from '../src/classify.js';

test('documentation classification is opt-in and never reveals the URL', () => {
  const url = 'https://docs.rs/serde/private?token=secret';
  assert.deepEqual(classify(url), { kind: 'other' });
  assert.deepEqual(classify(url, { context: true }), { kind: 'docs' });
  assert.ok(!JSON.stringify(classify(url, { context: true })).includes('secret'));
});
test('an arbitrary domain cannot claim to be an approved documentation host', () => {
  for (const url of ['https://youtube.com/watch?v=abc', 'https://bank.example/private', 'https://notdocs.rs/', 'https://docs.rs.evil.example/']) {
    assert.deepEqual(classify(url, { context: true }), { kind: 'other' }, url);
  }
});
test('localhost testing classification is unaffected by the setting', () => {
  for (const context of [true, false]) {
    assert.deepEqual(classify('http://localhost:3000/private', { context }), { kind: 'local', port: 3000 });
  }
});
