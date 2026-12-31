// Runs only on the listed documentation sites, and only once the person turned the setting on and allowed it. Tells the
// background which parts of the page are on screen as {key, words}. No text, title or address is sent, kept or logged.
(() => {
  // A copy left by an earlier load of the extension stops first.
  globalThis.parallaxStop?.();
  const ext = globalThis.browser ?? globalThis.chrome;
  if (location.protocol !== 'https:' || ext.extension?.inIncognitoContext) return;

  const { MAX_PARTS, wordsIn, cut, shown, keyOf } = globalThis.parallaxParts;
  const QUIET_MS = 1000;
  // Changed parts go at most this often: the app takes a flood as nothing on screen.
  const GAP_MS = 2000;
  const BLOCKS = 'p,li,pre,h1,h2,h3,h4,h5,h6,dt,dd,td,th,figcaption,blockquote,summary,caption,div,section';
  const LEFT_OUT = 'nav,header,footer,aside,script,style,noscript,template,svg,form,input,textarea,select,button,'
    + '[contenteditable]:not([contenteditable="false"]),[role="navigation"],[role="banner"],[role="complementary"],[role="contentinfo"]';
  // Numbered like the rest, so opening one does not renumber what follows, but not reported while closed.
  const HIDDEN = '[hidden],[aria-hidden="true"]';

  const stopped = new AbortController();
  let salt;
  let items = new Map();
  let near = new Set();
  let timer;
  let stale = true;
  let looking = false;
  let address = '';
  let last = '[]';
  let sentAt = -Infinity;
  let round = 0;
  let watch;
  let changes;

  const away = () => document.visibilityState !== 'visible' || !document.hasFocus();

  // The leaf elements holding text, with their place among all parts of the page.
  function read() {
    const root = document.querySelector('main,[role="main"]') ?? document.querySelector('article') ?? document.body;
    const texts = new Map();
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      const parent = node.parentElement;
      if (!parent) continue;
      const block = parent.closest('pre') ?? parent.closest(BLOCKS);
      if (!block || !root.contains(block)) continue;
      // The space between two coloured words of code is a text of its own; alone it makes no part.
      if (!texts.has(block) && !/\S/.test(node.data)) continue;
      const out = parent.closest(LEFT_OUT);
      if (out && out !== root && root.contains(out)) continue;
      if (!texts.has(block)) texts.set(block, []);
      texts.get(block).push(node.data);
    }
    const holders = new Set();
    for (const block of texts.keys()) {
      for (let up = block.parentElement; up && !holders.has(up); up = up.parentElement) holders.add(up);
    }
    const found = new Map();
    let place = 0;
    for (const [block, pieces] of texts) {
      if (holders.has(block)) continue;
      const { parts, words } = cut(wordsIn(pieces.join('')));
      if (!parts) continue;
      found.set(block, { place, parts, words });
      place += parts;
    }
    return found;
  }

  function rebuild() {
    watch.disconnect();
    near = new Set();
    items = read();
    stale = false;
    for (const element of items.keys()) watch.observe(element);
  }

  function onScreen() {
    const out = [];
    const viewport = document.documentElement.clientHeight || innerHeight;
    const inOrder = [...near].filter((element) => items.has(element)).sort((a, b) => items.get(a).place - items.get(b).place);
    for (const element of inOrder) {
      if (element.closest(HIDDEN)) continue;
      if (element.checkVisibility?.({ visibilityProperty: true, checkVisibilityCSS: true }) === false) continue;
      const { place, parts, words } = items.get(element);
      const box = element.getBoundingClientRect();
      for (const i of shown(box.top, box.height, parts, viewport)) {
        out.push({ part: place + i, words });
        if (out.length === MAX_PARTS) return out;
      }
    }
    return out;
  }

  function send(blocks) {
    const said = JSON.stringify(blocks);
    if (said === last) return;
    if (blocks.length) {
      const wait = sentAt + GAP_MS - Date.now();
      if (wait > 0) {
        clearTimeout(timer);
        timer = setTimeout(look, wait);
        return;
      }
      sentAt = Date.now();
    }
    last = said;
    const failed = () => { if (last === said) last = ''; };
    try {
      ext.runtime.sendMessage({ type: 'parallax-text', blocks }).then((reply) => { if (!reply?.ok) failed(); }, failed);
    } catch {
      // The extension was reloaded or removed; this copy can no longer reach it.
      stop();
    }
  }

  async function report() {
    const mine = ++round;
    const here = location.href.split('#')[0];
    const parts = away() ? [] : onScreen();
    const blocks = await Promise.all(parts.map(async ({ part, words }) => ({ key: await keyOf(salt, here, part), words })));
    if (mine === round && !stopped.signal.aborted) send(blocks);
  }

  function look() {
    timer = undefined;
    const here = location.href.split('#')[0];
    if (here !== address) stale = true;
    address = here;
    if (away()) return leave();
    if (stale) {
      // The observer says what is near once it has looked at the new elements; report then.
      rebuild();
      looking = items.size > 0;
      if (looking) return;
    }
    void report();
  }

  // Wait for a quiet moment. Scrolling only moves this along; nothing is measured until it stops.
  function soon() {
    clearTimeout(timer);
    timer = setTimeout(look, QUIET_MS);
  }

  function leave() {
    clearTimeout(timer);
    timer = undefined;
    round++;
    send([]);
  }

  function stop() {
    stopped.abort();
    clearTimeout(timer);
    watch?.disconnect();
    changes?.disconnect();
    try {
      ext.runtime.onMessage.removeListener(asked);
      ext.storage.onChanged.removeListener(switched);
    } catch {
      // Already cut off from the extension.
    }
  }

  function asked(message) {
    if (message?.type !== 'parallax-text-again') return;
    // Whatever is on screen now is said, also when it is what was said before.
    last = '';
    soon();
  }

  function switched(change, area) {
    if (area === 'local' && change.optionalBrowserContext && change.optionalBrowserContext.newValue !== true) stop();
  }

  globalThis.parallaxStop = stop;

  async function start() {
    const saved = await ext.storage.local.get(['optionalBrowserContext', 'docsTextSalt']);
    salt = saved?.docsTextSalt;
    if (stopped.signal.aborted || saved?.optionalBrowserContext !== true || !salt) return;
    watch = new IntersectionObserver((entries) => {
      for (const entry of entries) {
        if (entry.isIntersecting) near.add(entry.target);
        else near.delete(entry.target);
      }
      if (!looking) return soon();
      looking = false;
      void report();
    });
    // A page that keeps changing must not keep putting the report off, so this does not restart the wait.
    changes = new MutationObserver(() => {
      stale = true;
      timer ??= setTimeout(look, QUIET_MS);
    });
    changes.observe(document.body, { childList: true, subtree: true, characterData: true });
    const options = { signal: stopped.signal, passive: true };
    for (const name of ['scroll', 'resize']) addEventListener(name, soon, { ...options, capture: true });
    for (const name of ['focus', 'popstate', 'hashchange', 'pageshow']) addEventListener(name, soon, options);
    // Focus moving into a frame of this page also blurs the window; the page still has it.
    addEventListener('blur', () => setTimeout(() => !stopped.signal.aborted && !document.hasFocus() && leave()), options);
    addEventListener('pagehide', leave, options);
    document.addEventListener('visibilitychange', () => (document.visibilityState === 'visible' ? soon() : leave()), options);
    ext.runtime.onMessage.addListener(asked);
    ext.storage.onChanged.addListener(switched);
    soon();
  }

  void start().catch(stop);
})();
