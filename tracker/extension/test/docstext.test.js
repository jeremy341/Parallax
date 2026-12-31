import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';
import { DOCS_HOSTS } from '../src/classify.js';
import { checkedBlocks, createDocsText, DOCS_ORIGINS, isDocsAddress, wordAccess } from '../src/docstext.js';

const manifest = JSON.parse(await readFile(new URL('../manifest.json', import.meta.url), 'utf8'));
const block = { key: '0123456789abcdef', words: 50 };

test('the manifest asks for exactly the listed sites, over https, and only as an option', () => {
  assert.deepEqual(manifest.optional_host_permissions, DOCS_ORIGINS);
  assert.deepEqual(DOCS_ORIGINS, [...DOCS_HOSTS].map((h) => `https://${h}/*`));
  assert.deepEqual(manifest.optional_permissions, ['scripting']);
  assert.deepEqual(manifest.host_permissions, ['http://127.0.0.1:24826/*']);
});

test('only https on a listed host is a documentation address', () => {
  assert.ok(isDocsAddress('https://docs.rs/serde?x#y'));
  for (const url of ['http://docs.rs/', 'https://docs.rs.evil.example/', 'https://sub.docs.rs/', 'http://localhost:3000/', 'https://localhost/', 'about:blank', '', undefined]) {
    assert.ok(!isDocsAddress(url), String(url));
  }
});

test('only keys and word counts in fives pass', () => {
  assert.deepEqual(checkedBlocks([block]), [block]);
  assert.deepEqual(checkedBlocks([]), []);
  for (const bad of [
    null, 'x', Array(65).fill(block), [{ ...block, url: 'https://docs.rs' }], [{ key: 'ABCDEF0123456789', words: 50 }],
    [{ key: 'https://docs.rs/', words: 50 }], [{ ...block, words: 47 }], [{ ...block, words: 0 }], [{ ...block, words: '50' }], [null],
  ]) {
    assert.equal(checkedBlocks(bad), null, JSON.stringify(bad));
  }
});

test('Firefox alone is asked for data collection', () => {
  assert.equal(wordAccess(false).data_collection, undefined);
  assert.deepEqual(wordAccess(true).data_collection, ['websiteContent', 'websiteActivity']);
});

function browser({ on = true, granted = true, family = 'chrome' } = {}) {
  const calls = [];
  const sent = [];
  const local = { optionalBrowserContext: on };
  const session = {};
  const state = { granted, registered: [], front: 1, focused: true, tabs: [{ id: 1 }, { id: 2, incognito: true }], up: true };
  const area = (data) => ({ get: async (key) => ({ [key]: data[key] }), set: async (v) => Object.assign(data, v) });
  const ext = {
    runtime: { id: 'me' },
    storage: { local: area(local), session: area(session) },
    permissions: { contains: async () => state.granted, remove: async (p) => calls.push(['remove', p]) },
    scripting: {
      getRegisteredContentScripts: async () => state.registered,
      registerContentScripts: async (scripts) => (calls.push(['register', scripts[0]]), (state.registered = scripts)),
      unregisterContentScripts: async () => (calls.push(['unregister']), (state.registered = [])),
      executeScript: async ({ target, files }) => calls.push(['inject', target.tabId, files]),
    },
    tabs: {
      query: async (q) => (q.url ? state.tabs : [{ id: state.front }]),
      sendMessage: async (id, m) => calls.push(['ask', id, m.type]),
    },
    windows: { WINDOW_ID_NONE: -1, getLastFocused: async () => ({ id: 7, focused: state.focused }) },
  };
  const tabs = [];
  const docs = createDocsText(ext, {
    family,
    send: async (body) => { if (!state.up) throw new Error('off'); tabs.push('text'); sent.push(body); },
    sendTab: async (body) => tabs.push(body),
  });
  const sender = (tab = 1, over = {}) => ({ id: 'me', frameId: 0, url: 'https://docs.rs/serde', tab: { id: tab }, ...over });
  const say = (blocks = [block], from = sender()) => docs.message({ type: 'parallax-text', blocks }, from);
  return { ext, docs, calls, sent, tabs, local, state, sender, say, did: (name) => calls.filter((c) => c[0] === name) };
}

test('with the setting on and access allowed the script is registered once and put into open tabs', async () => {
  const b = browser();
  await b.docs.sync();
  await b.docs.sync();
  assert.equal(b.did('register').length, 1);
  const [, script] = b.did('register')[0];
  assert.deepEqual(script.matches, DOCS_ORIGINS);
  assert.deepEqual(script.js, ['textparts.js', 'content.js']);
  assert.equal(script.allFrames, undefined);
  assert.deepEqual(b.did('inject').map((c) => c[1]), [1], 'never a private tab');
  assert.match(b.local.docsTextSalt, /^[0-9a-f]{64}$/);
  const salt = b.local.docsTextSalt;
  await b.docs.sync({ fresh: true });
  assert.equal(b.did('inject').length, 2, 'open tabs after a reload of the extension');
  assert.equal(b.local.docsTextSalt, salt);
});

test('without access nothing is registered and the setting stays as it was', async () => {
  const b = browser({ granted: false });
  await b.docs.sync();
  assert.deepEqual(b.calls, []);
  assert.equal(b.local.optionalBrowserContext, true);
  assert.equal(b.local.docsTextSalt, undefined);
});

test('turning the setting off takes back what was shown, unregisters and gives up the access', async () => {
  const b = browser({ family: 'firefox' });
  await b.docs.sync();
  await b.say();
  b.local.optionalBrowserContext = false;
  await b.docs.sync();
  assert.deepEqual(b.sent.at(-1), { browser: 'firefox', blocks: [] });
  assert.equal(b.did('unregister').length, 1);
  assert.deepEqual(b.did('remove')[0][1], wordAccess(true));
  assert.ok(b.calls.findIndex((c) => c[0] === 'unregister') < b.calls.findIndex((c) => c[0] === 'remove'));
});

test('a report from our script on the tab in front is passed on', async () => {
  const b = browser();
  assert.deepEqual(await b.say(), { ok: true });
  assert.deepEqual(b.sent, [{ browser: 'chrome', blocks: [block] }]);
});

test('reports from anywhere else are refused', async () => {
  const b = browser();
  for (const from of [
    b.sender(1, { id: 'another' }), b.sender(1, { tab: undefined }), b.sender(1, { frameId: 3 }),
    b.sender(1, { url: 'http://localhost:3000/' }), b.sender(1, { url: 'https://example.com/' }),
    b.sender(1, { tab: { id: 1, incognito: true } }), b.sender(2),
  ]) {
    assert.deepEqual(await b.say([block], from), { ok: false });
  }
  b.state.focused = false;
  assert.deepEqual(await b.say(), { ok: false });
  b.state.focused = true;
  assert.deepEqual(await b.say([{ ...block, text: 'x' }]), { ok: false });
  b.local.optionalBrowserContext = false;
  assert.deepEqual(await b.say(), { ok: false });
  assert.deepEqual(b.sent, []);
});

test('only the tab that showed text may take it back, also from behind', async () => {
  const b = browser();
  await b.say();
  b.state.front = 3;
  assert.deepEqual(await b.say([], b.sender(3)), { ok: false });
  assert.deepEqual(await b.say([]), { ok: true });
  assert.deepEqual(await b.say([]), { ok: false });
  assert.deepEqual(b.sent.map((s) => s.blocks.length), [1, 0]);
});

test('the background takes the text back when the tab or window is left, and asks the one in front', async () => {
  for (const leave of [
    (b) => ((b.state.front = 3), b.docs.tabActivated(3)),
    (b) => b.docs.windowFocused(-1),
    (b) => b.docs.tabGone(1),
    (b) => b.docs.tabMoved(1, 'https://example.com/'),
  ]) {
    const b = browser();
    await b.say();
    await leave(b);
    assert.deepEqual(b.sent.map((s) => s.blocks.length), [1, 0]);
  }
  const b = browser();
  await b.say();
  await b.docs.tabMoved(1, 'https://docs.rs/tokio');
  await b.docs.tabActivated(1);
  await b.docs.windowFocused(7);
  assert.equal(b.sent.length, 1);
  assert.deepEqual(b.did('ask').map((c) => c[1]), [1, 1]);
});

test('access taken away stops reports from scripts still in open tabs', async () => {
  const b = browser();
  await b.say();
  b.state.granted = false;
  assert.deepEqual(await b.say(), { ok: false });
  assert.deepEqual(await b.say([]), { ok: true });
  assert.deepEqual(b.sent.map((s) => s.blocks.length), [1, 0]);
});

test('a tab chosen in a window behind leaves the page in front as it was', async () => {
  const b = browser();
  await b.say();
  await b.docs.tabActivated(9);
  assert.equal(b.sent.length, 1);
  assert.deepEqual(b.did('ask'), []);
});

test('the tab report says docs before the text goes, and empty text needs none', async () => {
  const b = browser({ family: 'firefox' });
  await b.say();
  await b.say([]);
  assert.deepEqual(b.tabs, [{ browser: 'firefox', kind: 'docs' }, 'text', 'text']);
});

test('once a minute the page in front is asked for its text again', async () => {
  const b = browser();
  await b.docs.tick();
  assert.deepEqual(b.did('ask'), [['ask', 1, 'parallax-text-again']]);
  b.state.focused = false;
  await b.docs.tick();
  b.state.focused = true;
  b.local.optionalBrowserContext = false;
  await b.docs.tick();
  assert.equal(b.did('ask').length, 1);
});

test('empty text is sent when the setting goes off or the access is removed', async () => {
  for (const end of [(b) => (b.local.optionalBrowserContext = false), (b) => (b.state.granted = false)]) {
    const b = browser();
    await b.docs.sync();
    await b.say();
    end(b);
    await b.docs.sync();
    assert.deepEqual(b.sent.map((s) => s.blocks.length), [1, 0]);
  }
});

test('a report the app did not take is answered so', async () => {
  const b = browser();
  b.state.up = false;
  assert.deepEqual(await b.say(), { ok: false });
});
