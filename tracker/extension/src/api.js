// Nothing here ever carries a URL, host name, title or page content; of a documentation page, only word counts and hashed keys.
// A supporting agent can use this version to choose extension compatibility policy.
import { EXTENSION_VERSION } from './version.js';

export const BASE = 'http://127.0.0.1:24826';
export const HOST_PERMISSION = `${BASE}/*`;
const TIMEOUT_MS = 3000;

async function request(path, init) {
  const res = await fetch(`${BASE}${path}`, { ...init, redirect: 'error', signal: AbortSignal.timeout(TIMEOUT_MS) });
  if (!res.ok) throw new Error(`parallax api ${res.status}`);
  return res.json();
}

export function sendTab({ browser, kind, port, category }) {
  const body = { browser, kind };
  if (kind === 'local') body.port = port;
  if (category) body.category = category;
  return request('/v1/browser/tab', {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
      'X-Parallax-Extension-Version': EXTENSION_VERSION,
    },
    body: JSON.stringify(body),
  });
}

// Which parts of a documentation page are on screen; none when no page text is in front.
export function sendText({ browser, blocks }) {
  return request('/v1/browser/text', {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
      'X-Parallax-Extension-Version': EXTENSION_VERSION,
    },
    body: JSON.stringify({ browser, blocks: blocks.map(({ key, words }) => ({ key, words })) }),
  });
}

// Today's top projects, for the popup. It only reads; an app from before this has no such call.
export function fetchToday() {
  return request('/v1/today', {
    headers: { 'X-Parallax-Extension-Version': EXTENSION_VERSION },
  });
}

export function fetchStatus() {
  return request('/v1/status', {
    headers: { 'X-Parallax-Extension-Version': EXTENSION_VERSION },
  });
}
