// The content script in a stand-in page: what it reports and when.
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';
import vm from 'node:vm';

const source = await Promise.all(['textparts.js', 'content.js'].map((f) => readFile(new URL(`../src/${f}`, import.meta.url), 'utf8')));

// Only the selectors the script uses: tags, [name], [name="value"] and :not.
function matches(el, selector) {
  return selector.split(',').some((part) => {
    const [, tag, rest] = /^([a-z0-9]*)(.*)$/.exec(part.trim());
    if (tag && el.tag !== tag) return false;
    for (const [, not, name, value] of rest.matchAll(/(:not\()?\[([a-z-]+)(?:="([^"]*)")?\]\)?/g)) {
      const has = name in el.attrs && (value === undefined || el.attrs[name] === value);
      if (has === Boolean(not)) return false;
    }
    return true;
  });
}

class Element {
  constructor(tag, attrs, children, box) {
    Object.assign(this, { tag, attrs, box, parentElement: null, nodes: [], children: [] });
    for (const child of children) {
      if (typeof child === 'string') this.nodes.push({ data: child, parentElement: this });
      else (child.parentElement = this, this.children.push(child), this.nodes.push(child));
    }
  }
  closest(selector) { for (let el = this; el; el = el.parentElement) if (matches(el, selector)) return el; return null; }
  contains(other) { for (let el = other; el; el = el.parentElement) if (el === this) return true; return false; }
  getBoundingClientRect() { return { top: this.box[0] - this.page.scrollY, height: this.box[1] }; }
  get page() { return this.parentElement ? this.parentElement.page : this.owner; }
  *walk() { for (const node of this.nodes) if (node instanceof Element) yield* node.walk(); else yield node; }
  find(selector) { if (matches(this, selector)) return this; for (const c of this.children) { const f = c.find(selector); if (f) return f; } return null; }
}
const h = (tag, attrs, ...children) => new Element(tag, attrs, children, attrs.box ?? [0, 0]);
const words = (n, word = 'word') => Array(n).fill(word).join(' ');

function page(body, { protocol = 'https:', incognito = false, on = true } = {}) {
  const listeners = {};
  const sent = [];
  const timers = new Map();
  let ids = 0;
  let now = 0;
  const state = { scrollY: 0, visible: 'visible', focus: true, reply: { ok: true }, observers: [], mutated: null, messages: [], storage: [], href: 'https://docs.rs/secret/page#frag', measured: 0 };
  body.owner = state;
  const listen = (name, fn, options) => (listeners[name] ??= []).push({ fn, signal: options?.signal });
  const fire = (name) => (listeners[name] ?? []).forEach((l) => l.signal?.aborted || l.fn());
  const event = (list) => ({ addListener: (fn) => list.push(fn), removeListener: (fn) => list.splice(list.indexOf(fn), 1) });
  // Hashing finishes on another thread, so it is waited for and not guessed at.
  const hashing = new Set();
  const digest = (...args) => {
    const work = crypto.subtle.digest(...args);
    hashing.add(work);
    void work.finally(() => hashing.delete(work));
    return work;
  };
  const sandbox = {
    TextEncoder, crypto: { subtle: { digest } }, Uint8Array, AbortController,
    Date: { now: () => now },
    NodeFilter: { SHOW_TEXT: 4 },
    location: { protocol, get href() { return state.href; } },
    innerHeight: 1000,
    document: {
      body,
      documentElement: { clientHeight: 1000 },
      get visibilityState() { return state.visible; },
      hasFocus: () => state.focus,
      querySelector: (s) => body.find(s),
      createTreeWalker: (root) => { const it = root.walk(); return { nextNode: () => it.next().value ?? null }; },
      addEventListener: listen,
    },
    addEventListener: listen,
    IntersectionObserver: class {
      constructor(callback) { this.callback = callback; this.seen = new Set(); state.observers.push(this); }
      observe(el) {
        // Like the real one: everything observed in one go arrives in one call.
        if (!this.seen.size) queueMicrotask(() => this.callback([...this.seen].map((target) => ({ target, isIntersecting: true }))));
        this.seen.add(el);
      }
      disconnect() { this.seen.clear(); }
    },
    MutationObserver: class { constructor(fn) { state.mutated = fn; } observe() {} disconnect() { state.mutated = null; } },
    setTimeout: (fn, ms = 0) => (timers.set(++ids, { fn, at: now + ms }), ids),
    clearTimeout: (id) => timers.delete(id),
    browser: {
      extension: { inIncognitoContext: incognito },
      runtime: { sendMessage: async (m) => (sent.push(JSON.parse(JSON.stringify(m))), state.reply), onMessage: event(state.messages) },
      storage: { local: { get: async () => ({ optionalBrowserContext: on, docsTextSalt: 'salt' }) }, onChanged: event(state.storage) },
    },
  };
  sandbox.globalThis = sandbox;
  vm.createContext(sandbox);
  for (const code of source) vm.runInContext(code, sandbox);
  const settle = async () => {
    do {
      await Promise.all(hashing);
      await new Promise((done) => setImmediate(done));
    } while (hashing.size);
  };
  const wait = async (ms) => {
    await settle();
    const end = now + ms;
    for (;;) {
      const due = [...timers].filter(([, t]) => t.at <= end).sort((a, b) => a[1].at - b[1].at)[0];
      if (!due) break;
      timers.delete(due[0]);
      now = due[1].at;
      due[1].fn();
      await settle();
    }
    now = end;
  };
  return { state, sent, fire, wait, listeners, sandbox, blocks: () => sent.at(-1)?.blocks, counts: () => sent.at(-1)?.blocks.map((b) => b.words) };
}

const article = () => h('body', {},
  h('nav', {}, h('p', {}, words(60))),
  h('main', {},
    h('header', {}, h('h1', {}, words(20))),
    h('p', { box: [100, 100] }, words(48, 'secretword')),
    h('div', {}, h('script', {}, words(80)), h('form', {}, h('p', {}, words(80)))),
    h('div', { hidden: '', box: [200, 100] }, h('p', { box: [200, 100] }, words(50))),
    h('div', { box: [300, 2000] }, h('pre', { box: [300, 2000] }, h('span', {}, words(100)), ' ', h('span', {}, words(100)))),
    h('p', { box: [3000, 100] }, words(30)),
  ),
  h('aside', {}, h('p', {}, words(60))),
);

test('the leaf text of the main content that is on screen is reported after a quiet second', async () => {
  const p = page(article());
  await p.wait(999);
  assert.equal(p.sent.length, 0);
  await p.wait(2000);
  assert.equal(p.sent.length, 1);
  // The paragraph, then the parts of the 200-word block that are half on screen (500 high each, from 300).
  assert.deepEqual(p.counts(), [45, 50]);
  p.state.scrollY = 2500;
  p.fire('scroll');
  await p.wait(1000);
  assert.deepEqual(p.counts(), [30]);
});

test('coloured code keeps its words apart', async () => {
  const spans = Array.from({ length: 20 }, () => [h('span', {}, 'word'), ' ']).flat();
  const p = page(h('body', {}, h('main', {}, h('pre', { box: [100, 100] }, ...spans))));
  await p.wait(3000);
  assert.deepEqual(p.counts(), [20]);
});

test('no text, title or address is in any message', async () => {
  const p = page(article());
  await p.wait(3000);
  const said = JSON.stringify(p.sent);
  assert.doesNotMatch(said, /secret|docs\.rs|page|frag/);
  for (const block of p.blocks()) {
    assert.deepEqual(Object.keys(block), ['key', 'words']);
    assert.match(block.key, /^[0-9a-f]{16}$/);
  }
});

test('the wait starts again while the page scrolls, and the same set is not sent twice', async () => {
  const p = page(article());
  await p.wait(3000);
  for (let i = 0; i < 5; i++) {
    p.fire('scroll');
    await p.wait(900);
  }
  await p.wait(1000);
  assert.equal(p.sent.length, 1);
});

test('hidden, unfocused and closing pages report nothing on screen at once, and coming back reports again', async () => {
  for (const [name, leave, back] of [
    ['visibilitychange', (s) => (s.visible = 'hidden'), (s) => (s.visible = 'visible')],
    ['blur', (s) => (s.focus = false), (s) => (s.focus = true)],
  ]) {
    const p = page(article());
    await p.wait(3000);
    const first = p.blocks();
    leave(p.state);
    p.fire(name);
    await p.wait(0);
    assert.deepEqual(p.blocks(), [], name);
    back(p.state);
    p.fire(name === 'blur' ? 'focus' : name);
    await p.wait(1000);
    assert.deepEqual(p.blocks(), first, name);
  }
});

test('focus moving into a frame of the page is not leaving it', async () => {
  const p = page(article());
  await p.wait(3000);
  p.fire('blur');
  await p.wait(0);
  assert.equal(p.sent.length, 1);
});

test('a page changed in place gets new keys, also one that never stops changing', async () => {
  const p = page(article());
  await p.wait(3000);
  const first = p.blocks();
  p.state.href = 'https://docs.rs/other';
  for (let i = 0; i < 8; i++) {
    p.state.mutated();
    await p.wait(500);
  }
  assert.equal(p.sent.length, 2);
  assert.notDeepEqual(p.blocks()[0].key, first[0].key);
});

test('a report the background refused is sent again, and it can ask for it', async () => {
  const p = page(article());
  p.state.reply = { ok: false };
  await p.wait(3000);
  p.fire('scroll');
  await p.wait(1000);
  assert.equal(p.sent.length, 2);
  p.state.reply = { ok: true };
  p.state.messages[0]({ type: 'parallax-text-again' });
  await p.wait(3000);
  assert.equal(p.sent.length, 3);
});

test('it stops when the setting is turned off, and a second copy stops the first', async () => {
  const p = page(article());
  await p.wait(3000);
  p.state.storage[0]({ optionalBrowserContext: { newValue: false } }, 'local');
  p.state.scrollY = 2500;
  p.fire('scroll');
  p.fire('pagehide');
  await p.wait(3000);
  assert.equal(p.sent.length, 1);
  const q = page(article());
  await q.wait(3000);
  for (const code of source) vm.runInContext(code, q.sandbox);
  await q.wait(3000);
  assert.equal(q.state.messages.length, 1);
});

test('nothing runs in a private window, on a plain http page or with the setting off', async () => {
  for (const options of [{ incognito: true }, { protocol: 'http:' }, { on: false }]) {
    const p = page(article(), options);
    await p.wait(3000);
    assert.equal(p.sent.length, 0, JSON.stringify(options));
    assert.equal(p.state.observers.length, 0);
  }
});

test('steady scrolling sends at most one set every two seconds, and then the last', async () => {
  const paragraphs = Array.from({ length: 40 }, (_, i) => h('p', { box: [i * 1000, 500] }, words(20)));
  const p = page(h('body', {}, h('main', {}, ...paragraphs)));
  await p.wait(2000);
  for (let i = 1; i <= 20; i++) {
    p.state.scrollY = i * 1000;
    p.fire('scroll');
    await p.wait(1050);
  }
  await p.wait(3000);
  // 21 seconds and a little: one at the start, then no closer together than two seconds.
  assert.ok(p.sent.length <= 13, `${p.sent.length} reports`);
  const [last] = p.blocks();
  p.state.messages[0]({ type: 'parallax-text-again' });
  await p.wait(3000);
  assert.deepEqual(p.blocks(), [last]);
});

test('asked again, it says what is on screen, also when that is nothing new', async () => {
  const p = page(article());
  await p.wait(3000);
  p.state.messages[0]({ type: 'parallax-text-again' });
  await p.wait(3000);
  assert.equal(p.sent.length, 2);
  assert.deepEqual(p.sent[1], p.sent[0]);
});

test('at most 64 parts are reported', async () => {
  const p = page(h('body', {}, h('main', {}, ...Array.from({ length: 100 }, (_, i) => h('p', { box: [i * 5, 5] }, words(20))))));
  await p.wait(3000);
  assert.equal(p.blocks().length, 64);
});
