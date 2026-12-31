// How a documentation page's text is cut into parts and which of them are on screen. A plain script, not a module, so it
// can run beside content.js in the page; tests import it for what it puts on globalThis.
(() => {
  const PART_WORDS = 50;
  const MAX_PARTS = 64;

  const wordsIn = (text) => text.match(/[\p{L}\p{M}\p{N}_]+(?:['’][\p{L}\p{M}\p{N}_]+)*/gu)?.length ?? 0;

  // An element's text as parts of about 50 words. The count sent is rounded down to fives: it says less about which page
  // it is, and never more than is there. Four words or fewer are not worth a part.
  function cut(words) {
    if (words <= 4) return { parts: 0, words: 0 };
    const parts = Math.max(1, Math.round(words / PART_WORDS));
    return { parts, words: Math.floor(words / parts / 5) * 5 };
  }

  // Which of an element's parts, all of one height, have at least half of that height in the viewport.
  function shown(top, height, parts, viewport) {
    const out = [];
    const each = height / parts;
    if (!(each > 0)) return out;
    for (let i = Math.max(0, Math.floor(-top / each)); i < parts; i++) {
      const from = top + i * each;
      if (from >= viewport) break;
      if (Math.min(from + each, viewport) - Math.max(from, 0) >= each / 2) out.push(i);
    }
    return out;
  }

  // 16 hex digits of the salted hash of the page and the part's place in it. The address goes no further than this.
  async function keyOf(salt, address, part) {
    const data = new TextEncoder().encode(JSON.stringify([salt, address.split('#')[0], part]));
    const hash = new Uint8Array(await crypto.subtle.digest('SHA-256', data));
    return Array.from(hash.subarray(0, 8), (byte) => byte.toString(16).padStart(2, '0')).join('');
  }

  globalThis.parallaxParts = { MAX_PARTS, wordsIn, cut, shown, keyOf };
})();
