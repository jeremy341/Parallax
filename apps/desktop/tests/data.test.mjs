// Run from apps/desktop: node --test tests/*.test.mjs (Node 24; no extra packages).
import assert from 'node:assert/strict';
import test from 'node:test';
import './resolve-ts.mjs';

const { byWeek, datesIn, rhythm } = await import('../src/lib/data/analytics.ts');
const { countedBreakdown } = await import('../src/lib/data/activity.ts');

test('the busiest weekday is by average, so a fifth Monday does not win it', () => {
	const dates = datesIn('custom', '2026-12-28', '2026-11-30', '2026-12-28'); // five Mondays, four Tuesdays
	const seconds = new Map();
	for (const d of ['2026-11-30', '2026-12-07', '2026-12-14', '2026-12-21', '2026-12-28']) seconds.set(d, 3600);
	for (const d of ['2026-12-01', '2026-12-08', '2026-12-15', '2026-12-22']) seconds.set(d, 4200);
	const r = rhythm(dates, seconds);
	assert.equal(r.busiest, 1); // Tuesday, although Monday has the larger total
	assert.equal(r.busiest_average_s, 4200);
});

test('streaks and averages only look at days with counted time', () => {
	const dates = ['2026-12-01', '2026-12-02', '2026-12-03', '2026-12-04'];
	const r = rhythm(dates, new Map([['2026-12-01', 60], ['2026-12-02', 120], ['2026-12-04', 60]]));
	assert.deepEqual([r.longest, r.worked, r.worked_average_s], [2, 3, 80]);
	assert.equal(rhythm(dates, new Map()).busiest, undefined);
});

test('weeks start on Monday, keep agent time apart and say how many days they hold', () => {
	const day = (date) => ({ date, counted_s: 10, agent_s: 3 });
	assert.deepEqual(byWeek(['2026-12-19', '2026-12-20', '2026-12-21'].map(day)), [
		{ date: '2026-12-19', counted_s: 20, agent_s: 6, days: 2 },
		{ date: '2026-12-21', counted_s: 10, agent_s: 3, days: 1 }
	]);
});

test('rounding each kind does not read as an overlap', () => {
	const s = 1 / 3600;
	const kinds = ['interaction', 'docs', 'typing', 'reading', 'editing', 'testing'];
	const spans = kinds.map((kind, i) => ({ start_h: i * 10.6 * s, end_h: (i + 1) * 10.6 * s, class: kind }));
	assert.equal(countedBreakdown(spans, 24).overlaps, false);
});

test('a kind from a newer server stays in the split as Other', () => {
	const b = countedBreakdown([{ start_h: 1, end_h: 2, class: 'future_kind' }], 24);
	assert.deepEqual(b.rows.map((r) => [r.id, r.seconds]), [['other', 3600]]);
});

test('a part-of-whole chart keeps the largest names, adds up the rest and loses nothing', async () => {
  const { topAndRest } = await import('../src/lib/data/analytics.ts');
  const totals = [['b', 5], ['', 7], ['a', 9], ['c', 3], ['d', 1], ['e', 0]].map(([name, counted_s]) => ({ name, counted_s }));
  const { shown, rest } = topAndRest(totals, 2);
  assert.deepEqual(shown.map((t) => t.name), ['a', '', 'b']);
  assert.equal(rest, 4);
  // One name over the limit is printed itself rather than hidden behind "Other".
  assert.equal(topAndRest(totals, 3).rest, 0);
});

test('a treemap gives each value its share of the area, inside the rectangle', async () => {
  const { squarify } = await import('../src/lib/charts/treemap.ts');
  const values = [9, 6, 4, 3, 2, 1, 1];
  const boxes = squarify(values, 400, 260);
  assert.equal(boxes.length, values.length);
  boxes.forEach((b, i) => {
    assert.ok(Math.abs(b.w * b.h - (values[i] / 26) * 400 * 260) < 0.01);
    assert.ok(b.x >= -0.01 && b.y >= -0.01 && b.x + b.w <= 400.01 && b.y + b.h <= 260.01);
  });
  assert.deepEqual(squarify([], 400, 260), []);
  assert.deepEqual(squarify([1], 0, 260), []);
});

test('languages and apps have their own colours, with text that reads on each', async () => {
  const { brandColour, inkOn } = await import('../src/lib/data/brand.ts');
  assert.equal(brandColour('language', 'Python'), '#3572a5');
  assert.equal(brandColour('editor', 'T3 Code'), brandColour('editor', 't3-code'));
  assert.notEqual(brandColour('language', 'C'), brandColour('language', 'C#'));
  assert.equal(brandColour('language', 'Brainfuck'), undefined);
  assert.equal(inkOn('#3572a5'), '#ffffff');
  assert.equal(inkOn('#f1e05a'), '#111111');
});

test('columns stack the largest names per day or week, and lose nothing', async () => {
  const { stacksOf } = await import('../src/lib/data/analytics.ts');
  const dates = ['2026-12-20', '2026-12-21', '2026-12-22'];
  const rows = [
    { date: '2026-12-20', name: 'A', value: 10 },
    { date: '2026-12-22', name: 'B', value: 30 },
    { date: '2026-12-22', name: '', value: 5 },
    { date: '2026-11-01', name: 'A', value: 99 }
  ];
  const by = (weekly) => stacksOf(rows, dates, weekly, (n) => n || 'Not reported', () => 'red');
  const days = by(false);
  assert.deepEqual(days.series.map((s) => [s.label, s.value]), [['B', 30], ['A', 10], ['Not reported', 5]]);
  assert.deepEqual(days.stacks.map((s) => [s.date, s.total, s.values]), [['2026-12-20', 10, [0, 10, 0]], ['2026-12-21', 0, [0, 0, 0]], ['2026-12-22', 35, [30, 0, 5]]]);
  assert.deepEqual(by(true).stacks.map((s) => [s.date, s.days, s.total]), [['2026-12-14', 1, 10], ['2026-12-21', 2, 35]]);
  // Nothing with a name is nothing to tell apart.
  assert.equal(stacksOf([{ date: dates[0], name: '', value: 1 }], dates, false, (n) => n, () => 'red'), undefined);
});

test("today's lanes join what is nearly touching and keep the counted seconds", async () => {
  const { lanesOf } = await import('../src/lib/charts/lanes.ts');
  const span = (start_h, end_h, tool, project = 'game') => ({ start_h, end_h, class: 'editing', project, tool });
  const day = lanesOf([span(9, 9.5, 'Zed'), span(9.51, 9.75, 'Zed'), span(9.8, 9.9, 'Zed', 'site'), span(13, 13.1, 'Codex'), span(14, 14, 'Codex')], 24);
  assert.deepEqual([day.from, day.to], [8, 14]);
  assert.deepEqual(day.lanes.map((l) => [l.label, l.blocks.length]), [['Zed', 2], ['Codex', 1]]);
  assert.equal(Math.round(day.lanes[0].blocks[0].seconds), Math.round((0.5 + 0.24) * 3600));
  assert.deepEqual(lanesOf([], 24).lanes, []);
});

test('a project folder named by a code is called an unnamed folder', async () => {
  const { projectName } = await import('../src/lib/data/format.ts');
  assert.equal(projectName('67eb4586ca667318'), 'Unnamed folder 67eb');
  assert.equal(projectName('0f8fad5b-d9cb-469f-a165-70867728950e'), 'Unnamed folder 0f8f');
  for (const name of ['jeremy341/Parallax', 'deadbeef', '202612282026', 'facade-of-code']) assert.equal(projectName(name), name);
  assert.equal(projectName(''), 'No project');
});
