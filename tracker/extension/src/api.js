// Nothing here ever carries a URL, title or page content.
// Agent handshake: accept this header on extension calls and return update policy fields from /v1/status.
import { EXTENSION_VERSION } from './version.js';

export const BASE = 'http://127.0.0.1:24826';
export const HOST_PERMISSION = `${BASE}/*`;
const TIMEOUT_MS = 3000;

async function request(path, init) {
  const res = await fetch(`${BASE}${path}`, { ...init, redirect: 'error', signal: AbortSignal.timeout(TIMEOUT_MS) });
  if (!res.ok) throw new Error(`parallax api ${res.status}`);
  return res.json();
}

export function sendTab({ browser, kind, port }) {
  const body = { browser, kind };
  if (kind === 'local') body.port = port;
  return request('/v1/browser/tab', {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
      'X-Parallax-Extension-Version': EXTENSION_VERSION,
    },
    body: JSON.stringify(body),
  });
}

export function fetchStatus() {
  return request('/v1/status', {
    headers: { 'X-Parallax-Extension-Version': EXTENSION_VERSION },
  });
}
