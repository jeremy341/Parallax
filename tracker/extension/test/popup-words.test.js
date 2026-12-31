import assert from 'node:assert/strict';
import { test } from 'node:test';
import { wordAccess } from '../src/docstext.js';

test('the popup asks for access inside the click, and offers it to someone who had the setting on', async (t) => {
  const elements = new Map();
  const element = (id) => {
    if (!elements.has(id)) elements.set(id, {
      dataset: {}, hidden: false, textContent: '', listeners: {},
      append() {}, setAttribute() {},
      addEventListener(name, fn) { this.listeners[name] = fn; },
    });
    return elements.get(id);
  };
  const order = [];
  let granted = false;
  let allow = false;
  const stored = { optionalBrowserContext: true };
  const globals = {
    document: { getElementById: element, createElement: () => ({}) },
    window: { addEventListener() {} },
    browser: {
      runtime: {},
      permissions: {
        contains: async (p) => p.permissions === undefined || granted,
        request: async (p) => { order.push(['request', p]); return (granted = allow); },
      },
      storage: { local: { get: async () => stored, set: async (v) => (order.push(['set', v.optionalBrowserContext]), Object.assign(stored, v)) } },
    },
    fetch: async () => { throw new Error('offline'); },
    setInterval: () => 1,
    clearInterval() {},
  };
  for (const [key, value] of Object.entries(globals)) {
    const original = Object.getOwnPropertyDescriptor(globalThis, key);
    Object.defineProperty(globalThis, key, { configurable: true, writable: true, value });
    t.after(() => (original ? Object.defineProperty(globalThis, key, original) : delete globalThis[key]));
  }
  const settle = () => new Promise(setImmediate);
  await import('../src/popup.js');
  await settle();
  const button = element('allow-words');
  assert.equal(button.hidden, false);
  assert.match(element('words-state').textContent, /No word counts yet/);
  assert.deepEqual(order, [], 'nothing is asked without a click');

  await button.listeners.click();
  assert.deepEqual(order, [['request', wordAccess(false)]]);
  assert.equal(button.hidden, false, 'refused: still offered, and the setting stays on');
  assert.equal(stored.optionalBrowserContext, true);

  const box = element('browser-context');
  order.length = 0;
  box.checked = false;
  await box.listeners.change();
  assert.deepEqual(order, [['set', false]]);
  assert.equal(element('words-state').hidden, true);
  assert.equal(button.hidden, true);

  order.length = 0;
  allow = true;
  box.checked = true;
  const changing = box.listeners.change();
  assert.equal(order[0]?.[0], 'request', 'asked before anything is awaited');
  await changing;
  assert.equal(button.hidden, true);
  assert.match(element('words-state').textContent, /Word counts are on/);
});
