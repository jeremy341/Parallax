import assert from 'node:assert/strict';
import test from 'node:test';

test('popup refreshes its device total and stops when closed', async (t) => {
  const elements = new Map();
  const element = (id) => {
    if (!elements.has(id)) elements.set(id, {
      dataset: {}, hidden: false, textContent: '', children: [],
      append(child) { this.children.push(child); },
      addEventListener() {},
      setAttribute() {},
    });
    return elements.get(id);
  };
  let poll;
  let close;
  let cleared;
  let count = 0;
  let result = { today_secs: 60 };
  let projects = [{ project: 'ada/game', secs: 45 }];
  const globals = {
    document: {
      getElementById: element,
      createElement: () => ({}),
    },
    window: {
      addEventListener(name, fn) { if (name === 'pagehide') close = fn; },
    },
    browser: {
      permissions: { contains: async () => true },
      storage: { local: { get: async () => ({}) } },
    },
    fetch: async (url, init) => {
      assert.equal(init.method, undefined, 'the popup only reads');
      assert.equal(init.body, undefined);
      if (url === 'http://127.0.0.1:24826/v1/today') {
        if (projects === null) return { ok: false, status: 404 };
        return { ok: true, json: async () => ({ projects }) };
      }
      count++;
      assert.equal(url, 'http://127.0.0.1:24826/v1/status');
      if (result === null) throw new Error('device agent stopped');
      return { ok: true, json: async () => result };
    },
    setInterval(fn, ms) {
      assert.equal(ms, 15_000);
      poll = fn;
      return 123;
    },
    clearInterval(id) { cleared = id; },
  };
  for (const [key, value] of Object.entries(globals)) {
    const original = Object.getOwnPropertyDescriptor(globalThis, key);
    Object.defineProperty(globalThis, key, { configurable: true, writable: true, value });
    t.after(() => original ? Object.defineProperty(globalThis, key, original) : delete globalThis[key]);
  }

  await import('../src/popup.js');
  await new Promise(setImmediate);
  assert.equal(count, 1);
  assert.equal(element('today').textContent, '1m');
  assert.equal(element('today').children[0].textContent, 'counted time today on this device');
  assert.equal(element('dashboard').href, 'https://parallax.dino.icu/me');
  assert.equal(element('top').textContent, 'Most today: game, 1m');
  result = { today_secs: 180 };
  await Promise.all([poll(), poll()]);
  assert.equal(count, 2, 'overlapping polls do not duplicate requests');
  assert.equal(element('today').textContent, '3m');
  projects = null;
  await poll();
  assert.equal(element('top').hidden, true, 'an app without the call still shows the total');
  assert.equal(element('today').textContent, '3m');
  result = null;
  await poll();
  assert.equal(element('today').hidden, true, 'do not keep showing an old total while offline');
  assert.equal(element('state').textContent, 'Parallax app not running');
  assert.equal(element('top').hidden, true);
  close();
  assert.equal(cleared, 123);
});
