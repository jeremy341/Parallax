// The file installed apps read to find an update. Run from apps/desktop: node --test tests/*.test.mjs.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { keyId, manifest } from '../scripts/update-manifest.mjs';

const read = (path) => JSON.parse(readFileSync(new URL(path, import.meta.url), 'utf8'));

test('latest.json names the installer on the release of its version, for 64-bit Windows', () => {
	const latest = manifest({ version: '1.2.3', repository: 'me/app', installer: 'App_1.2.3_x64-setup.exe', signature: 'sig', date: '2026-01-01T00:00:00.000Z' });
	assert.equal(latest.version, '1.2.3');
	assert.deepEqual(latest.platforms, {
		'windows-x86_64': { signature: 'sig', url: 'https://github.com/me/app/releases/download/v1.2.3/App_1.2.3_x64-setup.exe' }
	});
});

test('the key id is read from a signature and a public key alike', () => {
	const file = (bytes) => Buffer.from(`untrusted comment: x\n${Buffer.from(bytes).toString('base64')}\n`).toString('base64');
	const id = [1, 2, 3, 4, 5, 6, 7, 8];
	assert.equal(keyId(file([69, 100, ...id, ...Array(32).fill(9)])), keyId(file([69, 68, ...id, ...Array(64).fill(7)])));
	assert.equal(keyId(file([69, 100, ...id])), '0102030405060708');
});

test('the app only takes updates over HTTPS, from this repository', () => {
	const updater = read('../src-tauri/tauri.conf.json').plugins.updater;
	assert.deepEqual(updater.endpoints, ['https://github.com/jeremy341/Parallax/releases/latest/download/latest.json']);
	assert.ok(!updater.dangerousInsecureTransportProtocol);
	// The version is part of what is signed, so an old installer cannot be announced as a new one.
	assert.equal(updater.requireSignedVersion, true);
});
