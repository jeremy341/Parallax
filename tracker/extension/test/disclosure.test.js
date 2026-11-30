import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';

const manifest = JSON.parse(await readFile(new URL('../manifest.json', import.meta.url), 'utf8'));
const popup = await readFile(new URL('../src/popup.html', import.meta.url), 'utf8');

test('extension disclosures explain the local port and opt-in docs classification', () => {
  assert.match(manifest.description, /Page paths, query strings, titles, and content stay in the browser/i);
  assert.match(manifest.description, /localhost ports are sent only to map test apps to projects/i);
  assert.match(popup, /only the port is sent to the Parallax app on this device/i);
  assert.match(popup, /Optional documentation context is off by default and sends only a docs class/i);
  assert.doesNotMatch(popup, /Only a coarse docs\/testing\/other class is reported/);
});
