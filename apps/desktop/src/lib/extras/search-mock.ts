// The browser's stand-in for search, over the same made-up days as the other pages.
import { addDays, iso } from '../data/analytics';
import { mockLocalReport, mockState } from '../data/local-mock';
import { mockNotes } from './notes-mock';
import { mockSnapshots } from './snapshot-mock';
import type { SearchFound, SearchHit, SearchQuery } from './types';

const SUBJECTS = ['Open doors with a key', 'Fix the menu on small screens', 'Add a jump sound', 'Tidy the sign-up text'];

export async function mockSearch(query: SearchQuery): Promise<SearchFound> {
	const state = mockState();
	const empty = state === 'empty' || state === 'local-empty';
	const report = await mockLocalReport(new Date(), empty ? 'local-empty' : 'local');
	const words = query.text.toLowerCase().split(/\s+/).filter(Boolean);
	const all: SearchHit[] = [];
	for (const day of report.days) {
		const seen = new Set<string>();
		for (const s of day.spans) {
			const project = s.project;
			if (project && !seen.has(project)) all.push({ kind: 'project', date: day.date, at_ms: null, project, text: project, detail: null });
			if (words.length && s.tool && !seen.has(`${project}/${s.tool}`)) all.push({ kind: 'tool', date: day.date, at_ms: null, project, text: s.tool, detail: null });
			if (project) seen.add(project);
			seen.add(`${project}/${s.tool}`);
		}
	}
	report.commits.forEach((c, i) => all.push({ kind: 'commit', date: iso(new Date(c.at * 1000)), at_ms: c.at * 1000, project: c.project, text: SUBJECTS[i % SUBJECTS.length], detail: c.sha.slice(0, 7) }));
	if (!empty) {
		for (const n of mockNotes.list().notes) all.push({ kind: 'note', date: iso(new Date(n.at_ms)), at_ms: n.at_ms, project: n.project, text: n.text, detail: null });
		for (const s of await mockSnapshots.list()) all.push({ kind: 'snapshot', date: iso(new Date(s.at_ms)), at_ms: s.at_ms, project: s.project, text: s.note, detail: null });
	}
	const asked = words.length > 0 || !!query.project || !!query.from || !!query.to;
	const hits = all
		.filter((h) => {
			const said = `${h.text} ${h.project ?? ''} ${h.text.replaceAll('-', ' ')}`.toLowerCase();
			return asked && (!query.project || h.project === query.project) && (!query.from || h.date >= query.from) && (!query.to || h.date <= query.to) && words.every((w) => said.includes(w));
		})
		.sort((a, b) => b.date.localeCompare(a.date) || (b.at_ms ?? 0) - (a.at_ms ?? 0));
	return {
		hits: hits.slice(0, 200),
		total: hits.length,
		projects: [...new Set(report.days.flatMap((d) => d.spans.flatMap((s) => (s.project ? [s.project] : []))))].sort(),
		first_day: empty ? null : iso(addDays(new Date(), -34))
	};
}
