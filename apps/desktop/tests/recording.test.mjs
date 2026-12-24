import assert from 'node:assert/strict';
import test from 'node:test';
import './resolve-ts.mjs';

const { bufferedNow, expiringWords, fileSize, gapNow, gapWords, gaps, gapsBetween, keepingWords, kindWords, pictureEvery, stopwatch } = await import('../src/lib/recording/words.ts');

const status = (active, buffered_ms = 60_000) => ({
	interval_ms: 10_000,
	buffered_ms,
	settings: { buffer_min: 15 },
	active: active && { paused: false, missing: null, since_frame_ms: 2_000, keeping: [], ...active }
});

test('the time ready to save runs between pictures, never past the next one or the length of the buffer', () => {
	assert.equal(bufferedNow(status({}), 3_000), 65_000);
	assert.equal(bufferedNow(status({}), 60_000), 70_000);
	assert.equal(bufferedNow(status({ paused: true, since_frame_ms: null }), 60_000), 60_000);
	assert.equal(bufferedNow(status(null), 5_000), 60_000);
	assert.equal(bufferedNow(status({}, 930_000), 0), 900_000);
});

test('an overdue picture is a gap before the recorder says so', () => {
	assert.equal(gapNow(status({}), 10_000), null);
	assert.equal(gapNow(status({}), 14_000), 'stalled');
	assert.equal(gapNow(status({ missing: 'locked' }), 0), 'locked');
	assert.equal(gapNow(status({ paused: true, since_frame_ms: null }), 60_000), null);
});

test('an app in the way is named, so that it can be closed', () => {
	const vault = status({ missing: 'private', private_app: 'KeePassXC' });
	assert.equal(gapWords(vault, gapNow(vault, 0)), 'KeePassXC is open there and is never captured');
	assert.equal(gapWords(status({ private_app: null }), 'private'), 'An app that is never captured was open there');
	assert.equal(gapWords(vault, 'locked'), 'The computer was locked or showed a Windows security prompt');
});

test('sessions about to be deleted are announced', () => {
	const date = (ms) => `day ${ms}`;
	assert.equal(expiringWords({ expiring: null }, date), null);
	assert.match(expiringWords({ expiring: { count: 1, next_at: 7 } }, date), /^A kept session is deleted on day 7\./);
	assert.match(expiringWords({ expiring: { count: 3, next_at: 7 } }, date), /^3 kept sessions .* the first on day 7\./);
});

test('what is kept says why', () => {
	assert.equal(kindWords({ kind: 'clip', projects: [] }), 'Saved clip');
	assert.equal(kindWords({ kind: 'session', projects: ['a', 'b'] }), 'Session on a and b');
	assert.equal(kindWords({ kind: 'session', projects: [] }), 'Project session');
	const session = { kind: 'session', projects: ['a', 'b', 'c', 'd'] };
	assert.equal(keepingWords(status({ keeping: [session] })), 'Keeping the session on a and 3 more');
	assert.equal(keepingWords(status({ keeping: [session, { kind: 'manual', projects: [] }] })), 'Keeping everything from now on');
	assert.equal(keepingWords(status({})), null);
	assert.equal(keepingWords(status(null)), null);
});

test('gaps leave out captured time and the seconds around a pause', () => {
	const stretches = [
		{ from_ms: 0, to_ms: 20_000, cover: 'captured' },
		{ from_ms: 20_000, to_ms: 24_000, cover: 'edge' },
		{ from_ms: 24_000, to_ms: 60_000, cover: 'paused' },
		{ from_ms: 60_000, to_ms: 70_000, cover: 'captured' },
		{ from_ms: 70_000, to_ms: 90_000, cover: 'locked' }
	];
	assert.deepEqual(gaps(stretches).map((s) => s.cover), ['paused', 'locked']);
	assert.deepEqual(gapsBetween(stretches, 20_000, 60_000).map((s) => s.cover), ['paused']);
	assert.deepEqual(gapsBetween(stretches, 0, 10_000), []);
});

test('the pages say how often there is a picture as the recorder reports it', () => {
	assert.equal(pictureEvery(10_000), 'about every 10 seconds');
	assert.equal(pictureEvery(1_000), 'about every second');
});

test('times and sizes are short and never overstate', () => {
	assert.deepEqual([0, 9_999, 754_000, 3_754_000].map(stopwatch), ['0:00', '0:09', '12:34', '1:02:34']);
	assert.deepEqual([0, 400, 12_400_000, 2_000_000_000].map(fileSize), ['0 MB', '1 KB', '12 MB', '2 GB']);
});
