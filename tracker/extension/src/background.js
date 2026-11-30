import { fetchStatus, sendTab } from './api.js';
import { detectBrowser } from './browser.js';
import { classify } from './classify.js';
import { updateToolbarBadge } from './update.js';

const ext = globalThis.browser ?? globalThis.chrome;
const REPORT_ALARM = 'report';
const CONTEXT_KEY = 'optionalBrowserContext';
const BADGE_CHECK_INTERVAL_MS = 60_000;
let lastBadgeCheck = 0;

async function refreshUpdateBadge() {
  const action = ext.action ?? ext.browserAction;
  if (!action?.setBadgeText || Date.now() - lastBadgeCheck < BADGE_CHECK_INTERVAL_MS) return;
  lastBadgeCheck = Date.now();
  try {
    await updateToolbarBadge(action, await fetchStatus());
  } catch {
    // Keep the last known badge if the local agent is unavailable.
  }
}

async function contextEnabled() {
  const saved = await ext.storage.local.get(CONTEXT_KEY);
  return saved?.[CONTEXT_KEY] === true;
}

const family = detectBrowser({
  brands: globalThis.navigator?.userAgentData?.brands,
  userAgent: globalThis.navigator?.userAgent,
  hasBrowserInfo: typeof ext.runtime.getBrowserInfo === 'function',
});

async function reportActiveTab() {
  const win = await ext.windows.getLastFocused();
  if (!win?.focused) return;
  const [tab] = await ext.tabs.query({ active: true, windowId: win.id });
  if (!tab?.url) return;
  const result = tab.incognito ? { kind: 'other' } : classify(tab.url, { context: await contextEnabled() });
  await sendTab({ browser: family, ...result });
}

let running = false;
let queued = false;

async function report() {
  if (running) {
    queued = true;
    return;
  }
  running = true;
  try {
    do {
      queued = false;
      try {
        await reportActiveTab();
      } catch {
        // The app is not running or the tab went away. The next event retries.
      }
      await refreshUpdateBadge();
    } while (queued);
  } finally {
    running = false;
  }
}

async function ensureAlarm(name, periodInMinutes) {
  if (!(await ext.alarms.get(name))) ext.alarms.create(name, { periodInMinutes });
}

ext.storage.onChanged.addListener((changes, area) => {
  if (area === 'local' && Object.hasOwn(changes, CONTEXT_KEY)) report();
});
ext.tabs.onActivated.addListener(report);
ext.tabs.onUpdated.addListener((_id, change, tab) => {
  if (tab.active && (change.url || change.status === 'complete')) report();
});
ext.windows.onFocusChanged.addListener((windowId) => {
  if (windowId !== ext.windows.WINDOW_ID_NONE) report();
});
ext.alarms.onAlarm.addListener((alarm) => {
  if (alarm.name === REPORT_ALARM) report();
});

ensureAlarm(REPORT_ALARM, 1);
report();
