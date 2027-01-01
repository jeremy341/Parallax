// One day in order: stretches, notes and snapshots.
import assert from 'node:assert/strict';
import test from 'node:test';
import './resolve-ts.mjs';

const { dateOf, stretchesOf, timelineOf } = await import('../src/lib/data/day.ts');

const at = (hour, minute = 0) => new Date(2026, 11, 30, hour, minute).getTime() / 1000;
const span = (from, to, project = 'game', kind = 'editing') => ({ start: from, end: to, project, class: kind });
const report = { days: [{ date: '2026-12-30', agent_s: 0, spans: [span(at(11), at(11, 10)), span(at(9), at(9, 20)), span(at(9, 20) + 30, at(9, 40)), span(at(9, 40), at(9, 50), 'game', 'terminal')] }] };

test('stretches of the same work join over a short gap, and only counted time is added', () => {
	const s = stretchesOf(report, '2026-12-30');
	assert.deepEqual(
		s.map((x) => [x.start, x.end, x.counted_s, x.class]),
		[
			[at(9), at(9, 40), 40 * 60 - 30, 'editing'],
			[at(9, 40), at(9, 50), 600, 'terminal'],
			[at(11), at(11, 10), 600, 'editing']
		]
	);
	assert.deepEqual(stretchesOf(report, '2026-12-29'), []);
});

test('notes and snapshots of that day fall in their places', () => {
	const notes = [
		{ id: 1, at_ms: at(10) * 1000 },
		{ id: 2, at_ms: (at(10) - 86_400) * 1000 }
	];
	const shots = [{ id: 'a', at_ms: at(8) * 1000 }];
	const items = timelineOf(stretchesOf(report, '2026-12-30'), notes, shots, '2026-12-30');
	assert.deepEqual(items.map((i) => i.key), ['pa', `s${at(9)}`, `s${at(9, 40)}`, 'n1', `s${at(11)}`]);
	assert.equal(dateOf(at(0) * 1000), '2026-12-30');
});
