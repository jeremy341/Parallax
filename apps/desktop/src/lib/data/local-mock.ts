// Browser only: a made-up tracker report, so the this-computer screens can be drawn without a tracker.
// `?sample=local`, `?sample=local-empty` or `?sample=local-error` picks the state.
import { addDays, iso } from './analytics';
import type { LocalReport, LocalSpan } from './local';

const PROJECTS = ['sample-game', 'sample-site', null];
const KINDS = ['editing', 'typing', 'reading', 'terminal', 'bridge'];
const TOOLS = ['vscode', 'claude-code', 't3-code', 'terminal', 'codex', 'command-code'];
const LANGUAGES = ['TypeScript', 'Rust', 'Svelte'];

export function mockState(): string {
	if (typeof window === 'undefined') return '';
	const query = new URLSearchParams(window.location.search).get('sample');
	try {
		return query ?? sessionStorage.getItem('parallax.sample') ?? '';
	} catch {
		return query ?? '';
	}
}

export async function mockLocalReport(now = new Date(), state = mockState()): Promise<LocalReport> {
	if (state === 'local-error') throw new Error('The tracker couldn’t report from its own log. Run “parallax doctor” to see why.');
	const since = iso(addDays(now, -89));
	const report: LocalReport = { rule: 'parallax_1', labels: true, since, days: [], commits: [], prompts: [], heard: { agents: {}, editors: {} } };
	if (state === 'local-empty') return report;
	for (let ago = 34; ago >= 0; ago--) {
		const day = addDays(now, -ago);
		if (ago % 7 === 5) continue;
		const date = iso(day);
		const spans: LocalSpan[] = [];
		let at = day.getTime() / 1000 + (ago === 0 ? 9 : 15) * 3600;
		for (let i = 0; i < 4 + (ago % 4); i++) {
			const seconds = 420 + ((ago * 7 + i * 13) % 11) * 180;
			if (at + seconds > now.getTime() / 1000) break;
			spans.push({ start: at, end: at + seconds, project: PROJECTS[(ago + Math.floor(i / 2)) % PROJECTS.length], class: KINDS[(ago + i) % KINDS.length], tool: TOOLS[(ago + i) % TOOLS.length], language: LANGUAGES[(ago + i) % LANGUAGES.length] });
			at += seconds + 240;
		}
		report.days.push({ date, agent_s: 1800 + (ago % 5) * 900, agent_alone: { 'sample-game': 600 + (ago % 4) * 300, 'sample-site': 300 + (ago % 3) * 240 }, spans });
		report.prompts.push({ date, agent: 'claude-code', prompts: 3 + (ago % 6), words: 90 + ago * 4 });
		if (ago % 3 === 0) report.prompts.push({ date, agent: 'codex', prompts: 2, words: 41 });
		for (const s of spans.slice(0, 1)) {
			report.commits.unshift({ at: s.end, project: s.project, sha: `${((ago + 3) * 2654435761) % 0xfffffff}`.padStart(9, '0'), files: 1 + (ago % 4), added: 12 + ago, removed: ago % 9 });
		}
	}
	const at = now.getTime() / 1000;
	report.heard = { agents: { 'claude-code': at - 600, codex: at - 3 * 86400 }, editors: { vscode: at - 3600 } };
	return report;
}
