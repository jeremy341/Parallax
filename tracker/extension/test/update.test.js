import assert from 'node:assert/strict';
import { test } from 'node:test';

import { getUpdateNotice, toolbarBadgeText, updateToolbarBadge } from '../src/update.js';

test('the required update notice takes precedence and uses the reported update page', () => {
  const status = {
    min_extension_version: '0.2.0',
    latest_extension_version: '0.3.0',
    extension_update_url: 'https://updates.example/parallax/extension',
  };

  assert.deepEqual(getUpdateNotice(status, '0.1.20'), {
    kind: 'required',
    title: 'Update required',
    description: 'This extension is too old to report tracking reliably.',
    action: 'Update extension',
    url: 'https://updates.example/parallax/extension',
  });
  assert.equal(toolbarBadgeText(status, '0.1.20'), '!');
});

test('a newer release is a quiet update notice without a warning badge', () => {
  const status = {
    min_extension_version: '0.1.0',
    latest_extension_version: '0.2.0',
  };

  assert.deepEqual(getUpdateNotice(status, '0.1.20'), {
    kind: 'available',
    title: 'Update available',
    description: 'A newer Parallax extension is ready.',
    action: 'Get update',
    url: 'https://parallax.dino.icu/extension',
  });
  assert.equal(toolbarBadgeText(status, '0.1.20'), '');
});

test('unknown, current, and invalid agent version data do not invent an update', () => {
  assert.equal(getUpdateNotice({}, '0.1.20'), null);
  assert.equal(getUpdateNotice({ min_extension_version: '0.1.0', latest_extension_version: '0.1.20' }, '0.1.20'), null);
  assert.equal(getUpdateNotice({ min_extension_version: 'tomorrow' }, '0.1.20'), null);
  assert.equal(getUpdateNotice({ min_extension_version: '0.2.0', latest_extension_version: 'tomorrow' }, '0.1.20').kind, 'required');
  assert.equal(toolbarBadgeText({}, '0.1.20'), null);
});

test('an origin-only update target gets the extension path and unsafe links fall back', () => {
  assert.equal(
    getUpdateNotice({ latest_extension_version: '0.2.0', extension_update_origin: 'https://updates.example' }, '0.1.20').url,
    'https://updates.example/extension',
  );
  assert.equal(
    getUpdateNotice({ latest_extension_version: '0.2.0', extension_update_url: 'javascript:alert(1)' }, '0.1.20').url,
    'https://parallax.dino.icu/extension',
  );
});

test('the toolbar badge marks required updates and leaves unknown status untouched', async () => {
  const changes = [];
  const action = {
    setBadgeBackgroundColor: async (value) => changes.push(['color', value]),
    setBadgeText: async (value) => changes.push(['text', value]),
  };
  const stale = { min_extension_version: '0.2.0' };

  assert.equal(await updateToolbarBadge(action, stale, '0.1.20'), true);
  assert.equal(await updateToolbarBadge(action, {}, '0.1.20'), false);
  assert.deepEqual(changes, [
    ['color', { color: '#b42318' }],
    ['text', { text: '!' }],
  ]);
});
