// Run from apps/desktop: node --test tests/*.test.mjs (Node 24; no extra packages).
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';

// The app, the website and the server each ship their own build, so each holds a copy of the signup stage.
const read = (path) => readFileSync(new URL(path, import.meta.url), 'utf8').replaceAll('\r\n', '\n');

test('the three copies of the signup stage are the same file', () => {
	const app = read('../src/lib/signup/stage.js');
	assert.equal(read('../../../site/src/app/signup/stage.js'), app, 'site/src/app/signup/stage.js differs');
	assert.equal(read('../../../tracker/crates/server/static/signup.js'), app, 'tracker/crates/server/static/signup.js differs');
});
