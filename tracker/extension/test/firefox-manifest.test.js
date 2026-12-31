import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';
import { wordAccess } from '../src/docstext.js';

const manifest = JSON.parse(await readFile(new URL('../manifest.firefox.json', import.meta.url), 'utf8'));

test('Firefox declares required tab activity instead of claiming that it collects none', () => {
  assert.deepEqual(
    manifest.browser_specific_settings.gecko.data_collection_permissions.required,
    ['browsingActivity'],
  );
  // Word counts are asked for only when the setting is turned on, so an update asks existing users for nothing.
  assert.deepEqual(
    manifest.browser_specific_settings.gecko.data_collection_permissions.optional,
    wordAccess(true).data_collection,
  );
});
