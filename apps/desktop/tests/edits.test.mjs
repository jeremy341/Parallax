import assert from 'node:assert/strict';
import test from 'node:test';
import './resolve-ts.mjs';

const { areaBetween, nearest, nudge, ownBlocks, pictureRange, plural, reviewBlocks, skippedBlocks } = await import('../src/lib/recording/words.ts');
const { mockRecorder } = await import('../src/lib/recording/mock.ts');

const range = (start_ms, end_ms) => ({ start_ms, end_ms });
const size = { width: 1920, height: 1080 };

test('picked pictures give a time that holds the first and the last of them, in either order', () => {
	const times = [1000, 2000, 3000];
	assert.deepEqual(pictureRange(times, 0, 1), range(1000, 2001));
	assert.deepEqual(pictureRange(times, 2, 1), range(2000, 3001));
	assert.deepEqual(pictureRange(times, 1, 1), range(2000, 2001));
});

test('changing the view stays at the closest moment', () => {
	assert.equal(nearest([1000, 2000, 9000], 2600), 1);
	assert.equal(nearest([1000, 2000, 9000], 99_000), 2);
	assert.equal(nearest([5000], 0), 0);
});

test('an area drawn in any direction is whole pixels inside the picture', () => {
	assert.deepEqual(areaBetween({ x: 300.4, y: 200 }, { x: 100, y: -50 }, size), { x: 100, y: 0, width: 200, height: 200 });
	assert.deepEqual(areaBetween({ x: 1900, y: 1000 }, { x: 5000, y: 5000 }, size), { x: 1900, y: 1000, width: 20, height: 80 });
});

test('the arrow keys move and resize an area and never push it out of the picture', () => {
	const area = { x: 0, y: 1000, width: 100, height: 80 };
	assert.deepEqual(nudge(area, 'ArrowLeft', false, size), area);
	assert.deepEqual(nudge(area, 'ArrowDown', false, size), area);
	assert.equal(nudge(area, 'ArrowUp', false, size).y, 984);
	assert.equal(nudge(area, 'ArrowRight', true, size).width, 116);
	assert.equal(nudge(area, 'ArrowDown', true, size).height, 80);
	assert.equal(nudge({ ...area, width: 20 }, 'ArrowLeft', true, size).width, 16);
});

test('what is skipped between two pictures is told, but not the seconds around a pause', () => {
	const stretches = [
		{ from_ms: 0, to_ms: 20_000, cover: 'captured' },
		{ from_ms: 20_000, to_ms: 24_000, cover: 'edge' },
		{ from_ms: 24_000, to_ms: 60_000, cover: 'paused' },
		{ from_ms: 60_000, to_ms: 70_000, cover: 'captured' }
	];
	const own = ownBlocks(stretches, 5_000, [range(65_000, 75_000)]);
	assert.deepEqual(skippedBlocks(own, 25_000, 65_000).map((b) => b.words), ['Paused']);
	assert.deepEqual(skippedBlocks(own, 5_000, 15_000), []);
	const lost = [{ from_ms: 0, to_ms: 30_000, cover: 'lost' }];
	assert.deepEqual(ownBlocks(lost, 0, [range(0, 30_000)]).map((b) => b.words), ['Cut']);
	assert.equal(ownBlocks(lost, 0, [range(0, 20_000)]).length, 2);
	const review = { covered: [range(0, 10), range(40, 50)], gaps: [{ range: range(10, 20), reason: 'locked' }], cuts: [range(20, 40)] };
	assert.deepEqual(reviewBlocks(review).map((b) => b.kind), ['yes', 'no', 'cut', 'yes']);
	assert.deepEqual(skippedBlocks(reviewBlocks(review), 10, 40).map((b) => b.words), ['The computer was locked or showed a Windows security prompt', 'Cut']);
});

test('one and many', () => {
	assert.deepEqual([plural(1, 'picture'), plural(3, 'picture')], ['1 picture', '3 pictures']);
});

test('the browser sample follows the rule for cuts: from the last picture that stays to the next one', async () => {
	const [{ id, started_at }] = mockRecorder.list().filter((r) => r.kind === 'clip');
	const at = (s) => started_at + s * 1000;
	const edited = mockRecorder.edit(id, { do: 'cut', range: range(at(20), at(30) + 1) });
	assert.deepEqual(edited.review.cuts, [range(at(10), at(40))]);
	assert.equal(edited.review.covered_ms, 270_000);
	assert.equal(edited.cut_pictures, 2);
	assert.throws(() => mockRecorder.reviewPicture(id, at(20)));
	const open = mockRecorder.open(id);
	const after = mockRecorder.eraseCut(id);
	assert.deepEqual(after.review.cuts, edited.review.cuts);
	assert.equal(after.cut_pictures, 0);
	assert.equal(mockRecorder.open(id).frames.length, 29);
	assert.equal(open.frames.length, 31, 'what is on the screen does not change by itself');
});
