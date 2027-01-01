import { HOST_PERMISSION, fetchStatus, fetchToday } from './api.js';
import { wordAccess } from './docstext.js';
import { dashboardUrl, focusTime, pausedNote } from './format.js';
import { getUpdateNotice, updateToolbarBadge } from './update.js';

const STATUS_REFRESH_MS = 15_000;

const ext = globalThis.browser ?? globalThis.chrome;
const action = ext.action ?? ext.browserAction;
const $ = (id) => document.getElementById(id);

function show(id, text) {
  const el = $(id);
  el.hidden = text === null;
  if (text !== null && text !== undefined) el.textContent = text;
}

async function hasAccess() {
  try {
    return await ext.permissions.contains({ origins: [HOST_PERMISSION] });
  } catch {
    return true;
  }
}

// The app names no excluded or hidden project, so what it says can be shown as it is.
function showTop(top) {
  const name = typeof top?.project === 'string' ? top.project.split('/').pop() : null;
  show('top', name ? `Most today: ${name}, ${focusTime(top.secs)}` : null);
}

function render(state, status, top) {
  const ok = state === 'connected';
  $('state').dataset.ok = String(ok);
  $('state').textContent = {
    connected: 'Connected to Parallax',
    offline: 'Parallax app not running',
    blocked: 'Access to the Parallax app is turned off',
  }[state];
  show('today', null);
  if (ok) {
    const today = $('today');
    today.hidden = false;
    today.textContent = focusTime(status.today_secs);
    const caption = document.createElement('small');
    caption.textContent = 'counted time today on this device';
    today.append(caption);
  }
  showTop(ok ? top : null);
  show('note', ok ? pausedNote(status.paused_until) : null);
  if (state === 'offline') show('note', 'Start the Parallax app and this tab tracker reconnects by itself.');
  if (state === 'blocked') {
    show('note', 'The extension needs permission to reach the Parallax app on this computer. Nothing else is allowed.');
  }
  $('grant').hidden = state !== 'blocked';
  $('dashboard').href = dashboardUrl(status?.server);

  const notice = getUpdateNotice(status);
  const banner = $('update-banner');
  banner.hidden = !notice;
  if (!notice) return;
  banner.dataset.kind = notice.kind;
  banner.setAttribute('role', notice.kind === 'required' ? 'alert' : 'status');
  $('update-title').textContent = notice.title;
  $('update-description').textContent = notice.description;
  const link = $('update-link');
  link.href = notice.url;
  link.textContent = notice.action;
}

let refreshing = false;
async function refresh() {
  if (refreshing) return;
  refreshing = true;
  try {
    if (!(await hasAccess())) return render('blocked');
    const status = await fetchStatus();
    await updateToolbarBadge(action, status);
    const today = await fetchToday().catch(() => null);
    render('connected', status, today?.projects?.[0]);
  } catch {
    render('offline');
  } finally {
    refreshing = false;
  }
}

$('grant').addEventListener('click', async () => {
  try {
    await ext.permissions.request({ origins: [HOST_PERMISSION] });
  } catch {
  }
  refresh();
});

const context = $('browser-context');
const access = wordAccess(typeof ext.runtime?.getBrowserInfo === 'function');

// Says whether words are counted, and offers to allow it when the setting is on without access.
async function showWords() {
  let granted = false;
  try {
    granted = await ext.permissions.contains(access);
  } catch {
  }
  show('words-state', !context.checked ? null : granted
    ? 'Word counts are on for the documentation sites listed below.'
    : 'No word counts yet: the extension has no access to the documentation sites.');
  $('allow-words').hidden = !context.checked || granted;
}

// The browser only asks from inside a click, so this must run before anything is awaited.
async function askForWords() {
  try {
    return await ext.permissions.request(access);
  } catch {
    return false;
  }
}

ext.storage.local.get('optionalBrowserContext').then(value => {
  context.checked = value?.optionalBrowserContext === true;
}).catch(() => { context.checked = false; }).then(showWords);
context.addEventListener('change', async () => {
  const asked = context.checked ? askForWords() : null;
  // Saved without waiting for the answer: the popup may close while the browser asks.
  try { await ext.storage.local.set({ optionalBrowserContext: context.checked }); }
  catch { context.checked = false; }
  await asked;
  await showWords();
});
$('allow-words').addEventListener('click', async () => {
  await askForWords();
  await showWords();
});

void refresh();
const refreshTimer = setInterval(refresh, STATUS_REFRESH_MS);
window.addEventListener('pagehide', () => clearInterval(refreshTimer), { once: true });
