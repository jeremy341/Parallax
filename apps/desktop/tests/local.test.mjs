// The pages' numbers from this computer's tracker report: added up, never recounted.
import assert from 'node:assert/strict';
import test from 'node:test';
import './resolve-ts.mjs';

const { daysAgo, heardFrom, localDashboard, localProject, localPrompts, streakOf } = await import('../src/lib/data/local.ts');

const NOW = new Date(2026, 11, 27, 18, 0);
const at = (day, hour, minute = 0) => new Date(2026, 11, day, hour, minute).getTime() / 1000;
const span = (day, from, to, project, kind) => ({ start: at(day, ...from), end: at(day, ...to), project, class: kind });
const near = (got, want) => assert.ok(Math.abs(got - want) < 0.001, `${got} is not ${want}`);

const report = {
	rule: 'v11',
	since: '2026-09-29',
	days: [
		{ date: '2026-12-26', agent_s: 500, spans: [span(26, [10, 0], [10, 20], 'game', 'editing')] },
		{
			date: '2026-12-27',
			agent_s: 900,
			spans: [
				span(27, [9, 50], [10, 10], 'game', 'editing'),
				span(27, [10, 10], [10, 15], 'game', 'web_agent'),
				span(27, [11, 0], [11, 5], null, 'a_kind_from_later')
			]
		}
	],
	commits: [
		{ at: at(27, 10), project: 'game', sha: 'abcdef0123456', files: 2, added: 9, removed: 1 },
		{ at: at(26, 10), project: 'site', sha: 'ffffffffffff', files: 1, added: 1, removed: 0 }
	],
	prompts: [
		{ date: '2026-12-27', agent: 'claude-code', prompts: 3, words: 30 },
		{ date: '2026-12-26', agent: 'codex', prompts: 1, words: 6 },
		{ date: '2026-11-01', agent: 'codex', prompts: 9, words: 900 }
	],
	heard: { agents: {}, editors: {} }
};

test('a span over the hour is split between the hours, and nothing is added or lost', () => {
	const data = localDashboard(report, NOW, 'windows');
	const today = data.history.filter((e) => e.date === '2026-12-27' && e.kind === 'editing');
	assert.deepEqual(today.map((e) => [e.hour, e.counted_s]), [[9, 600], [10, 600]]);
	near(data.today.counted_s, 30 * 60);
	near(data.all_time_counted_s, 50 * 60);
	near(data.week.counted_s, 50 * 60);
	assert.equal(data.week.agent_s, 1400);
	assert.equal(data.today.agent_s, 900);
});

test('the app or editor and the language come from the spans, under names people know', () => {
	const labelled = {
		...report,
		labels: true,
		days: [
			{
				date: '2026-12-27',
				agent_s: 0,
				spans: [
					{ ...span(27, [9, 0], [9, 10], 'game', 'editing'), tool: 'vscode', language: 'Rust' },
					{ ...span(27, [9, 10], [9, 15], 'game', 'reading'), tool: 't3-code' },
					{ ...span(27, [9, 15], [9, 20], 'game', 'reading'), tool: 'command-code', language: 'Rust' },
					{ ...span(27, [9, 20], [9, 21], 'game', 'reading'), tool: 'claude-code' },
					{ ...span(27, [9, 21], [9, 22], 'game', 'reading'), tool: 'claude-desktop' }
				]
			}
		]
	};
	const data = localDashboard(labelled, NOW, 'windows');
	assert.deepEqual(data.history.map((e) => [e.editor, e.language, e.counted_s]), [['VS Code', 'Rust', 600], ['T3 Code', '', 300], ['Command Code', 'Rust', 300], ['Claude', '', 120]]);
	assert.deepEqual(data.languages, [{ name: 'Rust', seconds: 900 }]);
	near(data.today.counted_s, 22 * 60);
	assert.equal(data.today_spans[0].tool, 'VS Code');
	// One project's apps and languages each add up to its time, what has no name included.
	const project = localProject(labelled, 'game', NOW, 'windows');
	assert.deepEqual(project.apps, [{ name: 'VS Code', seconds: 600 }, { name: 'Command Code', seconds: 300 }, { name: 'T3 Code', seconds: 300 }, { name: 'Claude', seconds: 120 }]);
	assert.deepEqual(project.languages, [{ name: 'Rust', seconds: 900 }, { name: '', seconds: 420 }]);
});

test('the report keeps what it does not say unreported', () => {
	const data = localDashboard(report, NOW, 'windows');
	assert.equal(data.days.length, 30);
	assert.deepEqual(data.languages, []);
	assert.ok(data.history.every((e) => e.language === '' && e.editor === '' && e.agent_s === 0));
	assert.equal(data.today_detail.agent, undefined);
	assert.equal(data.today_detail.projects[0].agent_s, undefined);
	assert.deepEqual(data.local.agent_by_date, { '2026-12-26': 500, '2026-12-27': 900 });
	assert.equal(data.local.rule, 'v11');
});

test('time with no project and kinds the app does not know are kept', () => {
	const data = localDashboard(report, NOW, 'windows');
	assert.deepEqual(data.today_detail.projects.map((p) => [p.name, p.seconds, p.linkable]), [['game', 1500, true], ['', 300, false]]);
	assert.deepEqual(data.today_spans.map((s) => s.class), ['editing', 'interaction', 'other']);
	near(data.today_spans[0].start_h, 9 + 50 / 60);
});

test('a streak needs fifteen minutes a day and survives a quiet today', () => {
	const days = new Map([['2026-12-24', 900], ['2026-12-25', 3000], ['2026-12-26', 901], ['2026-12-27', 100]]);
	assert.equal(streakOf(days, '2026-12-27'), 3);
	assert.equal(streakOf(new Map([['2026-12-27', 900]]), '2026-12-27'), 1);
	assert.equal(streakOf(new Map([['2026-12-25', 900]]), '2026-12-27'), 0);
});

test("a project's page is its own time and commits", () => {
	const game = localProject(report, 'game', NOW, 'windows');
	near(game.total_counted_s, 45 * 60);
	assert.equal(game.week_agent_s, undefined);
	assert.deepEqual([game.commit_count, game.commits[0].short, game.commits[0].url], [1, 'abcdef0', null]);
	assert.equal(game.first_seen, at(26, 10));
	assert.equal(game.last_seen, at(27, 10, 15));
	assert.equal(localProject(report, 'nothing', NOW, 'windows'), undefined);
	assert.equal(localProject(report, '', NOW, 'windows'), undefined);
});

test('the time an agent ran alone is added up for the project, and unknown from an older tracker', () => {
	const day = (date, alone) => ({ date, agent_s: 900, ...(alone && { agent_alone: alone }), spans: date === '2026-12-26' ? [span(26, [10, 0], [10, 30], 'game', 'editing')] : [] });
	const told = { ...report, days: [day('2026-11-01', { game: 999 }), day('2026-12-26', { game: 600, site: 50 }), day('2026-12-27', { game: 120 })] };
	// The first day is older than the 30 on the page.
	assert.equal(localProject(told, 'game', NOW, 'windows').agent_alone_s, 720);
	const untold = { ...report, days: [day('2026-12-26'), day('2026-12-27', { game: 120 })] };
	assert.equal(localProject(untold, 'game', NOW, 'windows').agent_alone_s, undefined);
});

test('prompts are counted for the chosen days, under the names of the apps', () => {
	const week = localPrompts(report, { days: 7, project: null }, NOW);
	assert.deepEqual([week.total_prompts, week.avg_words, week.from, week.to], [4, 9, '2026-12-21', '2026-12-27']);
	assert.deepEqual(week.per_tool.map((t) => t.name).sort(), ['Claude', 'Codex']);
	assert.equal(week.per_day.length, 7);
	assert.deepEqual(week.per_day.slice(-2).map((d) => [d.prompts, d.tools]), [[1, { Codex: 1 }], [3, { Claude: 3 }]]);
	assert.equal(localPrompts({ ...report, prompts: [] }, { days: 7, project: null }, NOW).avg_words, null);
});

test('what reported is listed newest first, under one name each', () => {
	const seen = { vscode: at(26, 9), 'VS Code': at(27, 9), zed: at(20, 9) };
	assert.deepEqual(heardFrom(seen, ['VS Code']), [{ name: 'VS Code', at: at(27, 9) }, { name: 'zed', at: at(20, 9) }]);
	assert.equal(daysAgo(at(27, 0, 1), NOW), 'today');
	assert.equal(daysAgo(at(26, 23, 59), NOW), 'yesterday');
	assert.equal(daysAgo(at(20, 9), NOW), '7 days ago');
});
