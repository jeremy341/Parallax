import assert from 'node:assert/strict';
import { test } from 'node:test';

import { categoryOf, DOCS_HOSTS, SITE_CATEGORIES } from '../src/classify.js';

const LISTED = {
  video: ['youtube.com', 'www.youtube.com', 'm.youtube.com', 'www.twitch.tv', 'www.netflix.com', 'vimeo.com', 'www.dailymotion.com'],
  social: ['x.com', 'twitter.com', 'www.reddit.com', 'old.reddit.com', 'www.facebook.com', 'www.instagram.com', 'www.tiktok.com', 'www.linkedin.com', 'bsky.app', 'mastodon.social', 'news.ycombinator.com'],
  game: ['store.steampowered.com', 'lichess.org', 'www.chess.com'],
  chat: ['discord.com', 'app.slack.com', 'web.whatsapp.com', 'web.telegram.org', 'www.messenger.com', 'teams.microsoft.com'],
  deploying: ['vercel.com', 'app.netlify.com', 'railway.com', 'dashboard.render.com', 'dashboard.heroku.com'],
  planning: ['linear.app', 'trello.com'],
  design: ['www.figma.com'],
  meeting: ['meet.google.com', 'app.zoom.us'],
  mail: ['mail.google.com', 'outlook.live.com', 'outlook.office.com', 'mail.proton.me', 'app.fastmail.com'],
};

test('every listed host has its category, and no other host has one', () => {
  for (const [category, hosts] of Object.entries(LISTED)) {
    for (const host of hosts) assert.equal(categoryOf(`https://${host}/private/page?q=1`), category, host);
  }
  assert.equal(SITE_CATEGORIES.size, Object.values(LISTED).flat().length, 'a host added to the list is added here too');
  for (const host of DOCS_HOSTS) assert.equal(categoryOf(`https://${host}/`), undefined, host);
  for (const url of [
    'https://github.com/o/r/pull/1', 'https://youtube.com.evil.example/', 'https://notyoutube.com/', 'https://docs.youtube.com/',
    'https://example.com/youtube.com', 'http://localhost:3000/', 'file://youtube.com/x', 'chrome://youtube.com', 'not an address',
  ]) {
    assert.equal(categoryOf(url), undefined, url);
  }
});

test('the background sends a category only to an app that says it wants one', async (t) => {
  const sent = [];
  let url = 'https://www.youtube.com/watch?v=secret';
  let status = {};
  const listeners = {};
  const event = (name) => ({ addListener: (fn) => (listeners[name] = fn) });
  const globals = {
    browser: {
      runtime: { id: 'x', onInstalled: event('installed'), onMessage: event('message') },
      storage: { local: { get: async () => ({}) }, onChanged: event('storage') },
      windows: { WINDOW_ID_NONE: -1, getLastFocused: async () => ({ id: 1, focused: true }), onFocusChanged: event('focus') },
      tabs: { query: async () => [{ id: 1, url, active: true }], onActivated: event('activated'), onUpdated: event('updated'), onRemoved: event('removed') },
      permissions: { contains: async () => false, onAdded: event('added'), onRemoved: event('taken') },
      alarms: { get: async () => ({}), create() {}, onAlarm: event('alarm') },
    },
    fetch: async (address, init) => {
      if (init.method === 'POST') sent.push(JSON.parse(init.body));
      if (init.method !== 'POST' && !status) throw new Error('timed out');
      return { ok: true, json: async () => (init.method === 'POST' ? {} : status) };
    },
  };
  for (const [key, value] of Object.entries(globals)) {
    const original = Object.getOwnPropertyDescriptor(globalThis, key);
    Object.defineProperty(globalThis, key, { configurable: true, writable: true, value });
    t.after(() => (original ? Object.defineProperty(globalThis, key, original) : delete globalThis[key]));
  }
  const settle = () => new Promise((resolve) => setTimeout(resolve, 20));
  await import('../src/background.js');
  await settle();
  const report = async () => {
    sent.length = 0;
    listeners.updated(1, { title: 'A new title' }, { active: true });
    await settle();
    assert.equal(sent.length, 1);
    assert.ok(!JSON.stringify(sent[0]).match(/youtube|secret/i), 'no address or host name');
    return sent[0].category;
  };

  assert.equal(await report(), undefined, 'an older app says nothing of the setting');
  status = { window_kinds: false };
  assert.equal(await report(), undefined);
  status = null;
  assert.equal(await report(), undefined, 'the tab is still reported');
  status = { window_kinds: true };
  assert.equal(await report(), 'video');
  url = 'https://example.com/';
  assert.equal(await report(), undefined);
  // The person's own rules come with the status, and come before the list.
  status = { window_kinds: true, window_site_rules: [{ site: 'youtube.com', label: 'planning' }] };
  url = 'https://www.youtube.com/watch?v=secret';
  assert.equal(await report(), 'planning');
  url = 'https://docs.youtube.com/secret';
  assert.equal(await report(), 'planning', 'a rule covers a site’s subdomains');
});
