import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';
import { DOCS_HOSTS, SITE_CATEGORIES } from '../src/classify.js';

const manifest = JSON.parse(await readFile(new URL('../manifest.json', import.meta.url), 'utf8'));
const popup = await readFile(new URL('../src/popup.html', import.meta.url), 'utf8');

test('extension disclosures explain the local port and opt-in docs classification', () => {
  assert.match(manifest.description, /Page paths, query strings, titles, and content stay in the browser/i);
  assert.match(manifest.description, /localhost ports are sent only to map test apps to projects/i);
  assert.match(popup, /only the port is sent to the Parallax app on this device/i);
  assert.match(popup, /Documentation context is optional and off by default/i);
  for (const text of [manifest.description, popup]) {
    assert.match(text, /content stay in the browser/i);
    assert.match(text, /On the listed documentation sites, if you turn it on, the number of words on screen and a scrambled code for which part it is (also )?go to the (Parallax )?app/i);
  }
  assert.match(popup, /uploads them with the rest of your log/i);
  for (const host of DOCS_HOSTS) assert.ok(popup.includes(host), `the popup lists ${host}`);
  assert.match(popup, /If you turn on window kinds in the Parallax app, what a listed site is for/i);
  assert.match(popup, /The site's name stays in the browser\. It is off by default/i);
  for (const category of new Set(SITE_CATEGORIES.values())) assert.ok(popup.includes(category), `the popup names ${category}`);
  assert.doesNotMatch(popup, /Only a coarse docs\/testing\/other class is reported/);
});
