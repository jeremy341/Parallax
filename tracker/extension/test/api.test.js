import assert from 'node:assert/strict';
import { afterEach, test } from 'node:test';

import { fetchStatus, sendTab } from '../src/api.js';
import { EXTENSION_VERSION } from '../src/version.js';

const realFetch = globalThis.fetch;
afterEach(() => {
  globalThis.fetch = realFetch;
});

function stub(reply, status = 200) {
  const calls = [];
  globalThis.fetch = async (url, init) => {
    calls.push({ url, init });
    return { ok: status < 400, status, json: async () => reply };
  };
  return calls;
}

test('tab reports carry only the kind and what that kind needs', async () => {
  const calls = stub({});
  await sendTab({ browser: 'firefox', kind: 'other', port: 3000, host: 'https://secret.example/path' });
  await sendTab({ browser: 'chrome', kind: 'local', port: 3000, host: 'x.com' });
  await sendTab({ browser: 'firefox', kind: 'docs', url: 'https://docs.rs/private?token=secret' });
  const bodies = calls.map((c) => JSON.parse(c.init.body));
  assert.deepEqual(bodies, [
    { browser: 'firefox', kind: 'other' },
    { browser: 'chrome', kind: 'local', port: 3000 },
    { browser: 'firefox', kind: 'docs' },
  ]);
  for (const c of calls) {
    assert.equal(c.url, 'http://127.0.0.1:24826/v1/browser/tab');
    assert.equal(c.init.method, 'POST');
    assert.equal(c.init.redirect, 'error');
    assert.equal(c.init.headers['Content-Type'], 'application/json');
    assert.equal(c.init.headers['X-Parallax-Extension-Version'], EXTENSION_VERSION);
  }
});

test('status checks send the extension version without page data', async () => {
  const calls = stub({ today_secs: 0 });
  await fetchStatus();

  assert.equal(calls.length, 1);
  assert.equal(calls[0].url, 'http://127.0.0.1:24826/v1/status');
  assert.equal(calls[0].init.headers['X-Parallax-Extension-Version'], EXTENSION_VERSION);
  assert.equal(calls[0].init.body, undefined);
});

test('error replies reject', async () => {
  stub({ error: 'nope' }, 403);
  await assert.rejects(sendTab({ browser: 'chrome', kind: 'other' }));
});
