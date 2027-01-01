import { fetchStatus, sendTab, sendText } from './api.js';
import { detectBrowser } from './browser.js';
import { categoryOf, classify, isReportableTab } from './classify.js';
import { createDocsText } from './docstext.js';
import { updateToolbarBadge } from './update.js';

const ext = globalThis.browser ?? globalThis.chrome;
const REPORT_ALARM = 'report';
const CONTEXT_KEY = 'optionalBrowserContext';
const BADGE_CHECK_INTERVAL_MS = 60_000;
let lastBadgeCheck = 0;
const RULES_EVERY_MS = 60_000;
let rulesReadAt = 0;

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

const docsText = createDocsText(ext, { family, send: sendText, sendTab });
const settle = (work) => void work.catch(() => {});

async function reportActiveTab() {
  const win = await ext.windows.getLastFocused();
  if (!win?.focused) return;
  const [tab] = await ext.tabs.query({ active: true, windowId: win.id });
  if (!isReportableTab(tab)) return;
  const result = classify(tab.url, { context: await contextEnabled() });
  await sendTab({ browser: family, ...result, category: await wantedCategory(tab.url) });
}

// Sent only when the app says it wants it: an older app refuses a report with a field it doesn't know. The status also
// carries the person's own site rules, which are applied here so that the site's name stays in the browser.
let siteRules = [];
async function wantedCategory(url) {
  const listed = categoryOf(url, siteRules);
  // A page no list or earlier rule names is asked about at most once a minute, for a rule added since.
  if (!listed && Date.now() - rulesReadAt < RULES_EVERY_MS) return undefined;
  // A status that can't be read costs the category, never the report.
  const status = await fetchStatus().catch(() => null);
  if (!status) return undefined;
  rulesReadAt = Date.now();
  siteRules = Array.isArray(status.window_site_rules) ? status.window_site_rules : [];
  return status.window_kinds === true ? categoryOf(url, siteRules) : undefined;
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
  if (area !== 'local' || !Object.hasOwn(changes, CONTEXT_KEY)) return;
  report();
  settle(docsText.sync());
});
ext.tabs.onActivated.addListener((active) => {
  report();
  settle(docsText.tabActivated(active.tabId));
});
ext.tabs.onUpdated.addListener((id, change, tab) => {
  // A new title is reported too: the app holds a site's category to the window title it arrived beside.
  if (tab.active && (change.url || change.title || change.status === 'complete')) report();
  if (change.url) settle(docsText.tabMoved(id, change.url));
});
ext.tabs.onRemoved.addListener((id) => settle(docsText.tabGone(id)));
ext.windows.onFocusChanged.addListener((windowId) => {
  if (windowId !== ext.windows.WINDOW_ID_NONE) report();
  settle(docsText.windowFocused(windowId));
});
ext.permissions.onAdded.addListener(() => settle(docsText.sync()));
ext.permissions.onRemoved.addListener(() => settle(docsText.sync()));
ext.runtime.onInstalled.addListener(() => settle(docsText.sync({ fresh: true })));
ext.runtime.onMessage.addListener((message, sender, reply) => {
  if (message?.type !== 'parallax-text') return false;
  docsText.message(message, sender).then(reply, () => reply({ ok: false }));
  return true;
});
ext.alarms.onAlarm.addListener((alarm) => {
  if (alarm.name !== REPORT_ALARM) return;
  report();
  settle(docsText.tick());
});

ensureAlarm(REPORT_ALARM, 1);
report();
settle(docsText.sync());
