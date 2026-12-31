// The background's half of word counts on documentation sites: keeps the content script registered only while the person
// has the setting on and has allowed it, and passes on what the script says is on screen.
import { DOCS_HOSTS } from './classify.js';

export const DOCS_ORIGINS = [...DOCS_HOSTS].map((host) => `https://${host}/*`);
const SCRIPT = { id: 'parallax-text', js: ['textparts.js', 'content.js'] };
const CONTEXT_KEY = 'optionalBrowserContext';
const SALT_KEY = 'docsTextSalt';
const SHOWN_KEY = 'docsTextTab';
const MAX_PARTS = 64;

// What to ask for, hold and give back. Only Firefox knows `data_collection`.
export function wordAccess(firefox) {
  const access = { permissions: ['scripting'], origins: DOCS_ORIGINS };
  if (firefox) access.data_collection = ['websiteContent', 'websiteActivity'];
  return access;
}

export function isDocsAddress(address) {
  try {
    const url = new URL(address);
    return url.protocol === 'https:' && DOCS_HOSTS.has(url.hostname);
  } catch {
    return false;
  }
}

// The parts of a message, rebuilt from the two fields allowed, or null when anything else is in it.
export function checkedBlocks(blocks) {
  if (!Array.isArray(blocks) || blocks.length > MAX_PARTS) return null;
  const ok = blocks.every((b) => b && Object.keys(b).length === 2 && typeof b.key === 'string' && /^[0-9a-f]{16}$/.test(b.key)
    && Number.isInteger(b.words) && b.words >= 10 && b.words <= 1000 && b.words % 10 === 0);
  return ok ? blocks.map(({ key, words }) => ({ key, words })) : null;
}

export function createDocsText(ext, { family, send, sendTab }) {
  const firefox = family === 'firefox';
  let queue = Promise.resolve();
  // One thing at a time, so what is in front is reported in the order it happened.
  const next = (work) => {
    const done = queue.then(work);
    queue = done.catch(() => {});
    return done;
  };

  const enabled = async () => (await ext.storage.local.get(CONTEXT_KEY))?.[CONTEXT_KEY] === true;
  // Which tab's text the app was last told of; kept where it outlives a sleeping service worker.
  let shownTab = null;
  const shown = async () => (ext.storage.session ? (await ext.storage.session.get(SHOWN_KEY))?.[SHOWN_KEY] ?? null : shownTab);
  const setShown = async (tab) => {
    shownTab = tab;
    await ext.storage.session?.set({ [SHOWN_KEY]: tab });
  };

  async function clearNow() {
    if ((await shown()) === null) return;
    await setShown(null);
    await send({ browser: family, blocks: [] }).catch(() => {});
  }

  async function registered() {
    return (await ext.scripting.getRegisteredContentScripts({ ids: [SCRIPT.id] })).length > 0;
  }

  // Tabs already open get no registered script until they load again.
  async function inject() {
    for (const tab of await ext.tabs.query({ url: DOCS_ORIGINS })) {
      if (tab.incognito) continue;
      await ext.scripting.executeScript({ target: { tabId: tab.id }, files: SCRIPT.js }).catch(() => {});
    }
  }

  // `fresh` is an install, update or reload of the extension, after which open tabs have no working script.
  async function syncNow({ fresh = false } = {}) {
    const on = await enabled();
    if (on && (await ext.permissions.contains(wordAccess(firefox)))) {
      if (!(await ext.storage.local.get(SALT_KEY))?.[SALT_KEY]) {
        const salt = Array.from(crypto.getRandomValues(new Uint8Array(32)), (b) => b.toString(16).padStart(2, '0')).join('');
        await ext.storage.local.set({ [SALT_KEY]: salt });
      }
      const already = await registered();
      if (!already) {
        await ext.scripting.registerContentScripts([{ ...SCRIPT, matches: DOCS_ORIGINS, runAt: 'document_idle', persistAcrossSessions: true }]);
      }
      if (fresh || !already) await inject();
      return;
    }
    await clearNow();
    // Without the permission there is no `scripting` to unregister with, and nothing stays registered for those sites.
    if (ext.scripting && (await registered())) await ext.scripting.unregisterContentScripts({ ids: [SCRIPT.id] });
    if (!on) await ext.permissions.remove(wordAccess(firefox)).catch(() => {});
  }

  async function inFront(tabId) {
    const win = await ext.windows.getLastFocused();
    if (!win?.focused) return false;
    const [tab] = await ext.tabs.query({ active: true, windowId: win.id });
    return tab?.id === tabId;
  }

  async function accept(message, sender) {
    const blocks = checkedBlocks(message.blocks);
    const tab = sender.tab;
    if (!blocks || sender.id !== ext.runtime.id || !tab || tab.incognito || sender.frameId !== 0 || !isDocsAddress(sender.url)) {
      return { ok: false };
    }
    if (!(await enabled())) return { ok: false };
    // Access taken away in the browser's own settings leaves scripts running in tabs already open.
    if (blocks.length && !(await ext.permissions.contains(wordAccess(firefox)))) return { ok: false };
    // A tab may take back what it showed after it is no longer in front.
    if (blocks.length === 0 ? (await shown()) !== tab.id : !(await inFront(tab.id))) return { ok: false };
    await setShown(blocks.length ? tab.id : null);
    try {
      // The app takes text only from a browser whose own latest tab report says docs.
      if (blocks.length) await sendTab({ browser: family, kind: 'docs' });
      await send({ browser: family, blocks });
    } catch {
      return { ok: false };
    }
    return { ok: true };
  }

  const again = (tabId) => ext.tabs.sendMessage(tabId, { type: 'parallax-text-again' }).catch(() => {});

  return {
    sync: (options) => next(() => syncNow(options)),
    message: (message, sender) => next(() => accept(message, sender)),
    // Once a minute: the app forgets the text on a pause or a flood, so the page in front says it again.
    tick: () => next(async () => {
      if (!(await enabled())) return;
      const win = await ext.windows.getLastFocused();
      if (!win?.focused) return;
      const [tab] = await ext.tabs.query({ active: true, windowId: win.id });
      if (tab) await again(tab.id);
    }),
    tabActivated: (tabId) => next(async () => {
      // A tab chosen in a window behind changes nothing about the page in front.
      if (!(await inFront(tabId))) return;
      if ((await shown()) !== tabId) await clearNow();
      if (await enabled()) await again(tabId);
    }),
    windowFocused: (windowId) => next(async () => {
      const [tab] = windowId === ext.windows.WINDOW_ID_NONE ? [] : await ext.tabs.query({ active: true, windowId });
      if (!tab || (await shown()) !== tab.id) await clearNow();
      if (tab && (await enabled())) await again(tab.id);
    }),
    tabGone: (tabId) => next(async () => {
      if ((await shown()) === tabId) await clearNow();
    }),
    tabMoved: (tabId, address) => next(async () => {
      if (!isDocsAddress(address) && (await shown()) === tabId) await clearNow();
    }),
  };
}
