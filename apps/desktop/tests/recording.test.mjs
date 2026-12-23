import assert from 'node:assert/strict';
import test from 'node:test';
import './resolve-ts.mjs';

const { capturedNow, fileSize, gapNow, gaps, gapsBetween, stopwatch } = await import('../src/lib/recording/words.ts');

const status = (active) => ({
	interval_ms: 10_000,
	active: { paused_by: null, missing: null, captured_ms: 60_000, since_frame_ms: 2_000, ...active }
});

test('the timer runs between pictures but never past the next one', () => {
	assert.equal(capturedNow(status({}), 3_000), 65_000);
	assert.equal(capturedNow(status({}), 60_000), 70_000);
	assert.equal(capturedNow(status({ paused_by: 'user', since_frame_ms: null }), 60_000), 60_000);
	assert.equal(capturedNow({ interval_ms: 10_000, active: null }, 5_000), 0);
});

test('an overdue picture is a gap before the recorder says so', () => {
	assert.equal(gapNow(status({}), 10_000), null);
	assert.equal(gapNow(status({}), 14_000), 'stalled');
	assert.equal(gapNow(status({ missing: 'locked' }), 0), 'locked');
	assert.equal(gapNow(status({ paused_by: 'user', since_frame_ms: null }), 60_000), null);
});

test('gaps leave out captured time and the seconds around a pause', () => {
	const segments = [
		{ from_ms: 0, to_ms: 20_000, cover: 'captured' },
		{ from_ms: 20_000, to_ms: 24_000, cover: 'edge' },
		{ from_ms: 24_000, to_ms: 60_000, cover: 'paused' },
		{ from_ms: 60_000, to_ms: 70_000, cover: 'captured' },
		{ from_ms: 70_000, to_ms: 90_000, cover: 'locked' }
	];
	assert.deepEqual(gaps(segments).map((s) => s.cover), ['paused', 'locked']);
	assert.deepEqual(gapsBetween(segments, 20_000, 60_000).map((s) => s.cover), ['paused']);
	assert.deepEqual(gapsBetween(segments, 0, 10_000), []);
});

test('times and sizes are short and never overstate', () => {
	assert.deepEqual([0, 9_999, 754_000, 3_754_000].map(stopwatch), ['0:00', '0:09', '12:34', '1:02:34']);
	assert.deepEqual([0, 400, 12_400_000, 2_000_000_000].map(fileSize), ['0 MB', '1 KB', '12 MB', '2 GB']);
});
