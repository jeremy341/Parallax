// One week beside the one before, added up from the tracker's report.
import assert from 'node:assert/strict';
import test from 'node:test';
import './resolve-ts.mjs';

const { mondayOf, weekOf } = await import('../src/lib/data/week.ts');

const day = (date, ...spans) => ({ date, agent_s: 0, spans: spans.map(([minutes, project, kind = 'editing']) => ({ start: 0, end: minutes * 60, project, class: kind })) });
const report = (days) => ({ since: '2026-10-04', days });

// 2027-01-01 is a Friday.
const DAYS = [day('2026-12-21', [60, 'game']), day('2026-12-26', [600, 'late']), day('2026-12-28', [30, 'game'], [10, null, 'terminal']), day('2026-12-31', [20, 'site']), day('2027-01-01', [45, 'site'])];

test('a week starts on its Monday', () => {
	assert.equal(mondayOf('2027-01-01'), '2026-12-28');
	assert.equal(mondayOf('2026-12-28'), '2026-12-28');
	assert.equal(mondayOf('2027-01-03'), '2026-12-28');
});

test('this week is set beside the same days of the week before', () => {
	const w = weekOf(report(DAYS), '2027-01-01');
	assert.equal(w.from, '2026-12-28');
	assert.equal(w.to, '2027-01-03');
	assert.equal(w.compared, 5);
	assert.equal(w.total.counted_s, 105 * 60);
	assert.equal(w.total.days_worked, 3);
	assert.deepEqual(w.total.best, { date: '2027-01-01', counted_s: 45 * 60 });
	assert.deepEqual(w.total.top, { project: 'site', counted_s: 65 * 60 });
	// Saturday the 26th is past the fifth day.
	assert.equal(w.previous.counted_s, 60 * 60);
	assert.equal(w.streak, 2);
	assert.equal(w.earlier, true);
	assert.equal(w.running, true);
});

test('a past week is whole, and a date out of range is brought in', () => {
	const w = weekOf(report(DAYS), '2027-01-01', '2026-12-23');
	assert.equal(w.from, '2026-12-21');
	assert.equal(w.compared, 7);
	assert.equal(w.total.counted_s, 660 * 60);
	assert.equal(w.earlier, false);
	assert.equal(w.streak, 0);
	assert.equal(weekOf(report(DAYS), '2027-01-01', '2028-01-01').from, '2026-12-28');
	assert.equal(weekOf(report(DAYS), '2027-01-01', 'nonsense').from, '2026-12-28');
});

test('with nothing counted there is nothing to compare', () => {
	const w = weekOf(report([]), '2027-01-01');
	assert.equal(w.total.best, null);
	assert.equal(w.total.top, null);
	assert.equal(w.previous, null);
	assert.equal(w.earlier, false);
});
