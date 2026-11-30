import { HOST_PERMISSION, fetchStatus } from './api.js';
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

function render(state, status) {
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
    caption.textContent = 'focus time today on this device';
    today.append(caption);
  }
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
    render('connected', status);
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
ext.storage.local.get('optionalBrowserContext').then(value => {
  context.checked = value?.optionalBrowserContext === true;
}).catch(() => { context.checked = false; });
context.addEventListener('change', async () => {
  try { await ext.storage.local.set({ optionalBrowserContext: context.checked }); }
  catch { context.checked = false; }
});

void refresh();
const refreshTimer = setInterval(refresh, STATUS_REFRESH_MS);
window.addEventListener('pagehide', () => clearInterval(refreshTimer), { once: true });
