import type { ClassId } from './types';

/** 0 → "0m", 59 → "<1m", 3700 → "1h 1m". */
export function duration(seconds: number): string {
	if (!(seconds > 0)) return '0m';
	if (seconds < 60) return '<1m';
	const minutes = Math.floor(seconds / 60);
	const h = Math.floor(minutes / 60);
	return h ? `${h}h ${minutes % 60}m` : `${minutes}m`;
}

/** The exact figure, for titles and screen readers: "1h 2m 5s". */
export function exactDuration(raw: number): string {
	const seconds = Math.round(raw);
	if (seconds <= 0) return 'Under 1s';
	if (seconds < 60) return `${seconds}s`;
	return seconds % 60 ? `${duration(seconds)} ${seconds % 60}s` : duration(seconds);
}

/** Hours with one decimal for axes: 5400 → "1.5 h". */
export const hoursLabel = (seconds: number) => {
	const h = seconds / 3600;
	return `${h >= 10 ? Math.round(h) : Math.round(h * 10) / 10} h`;
};

export function percentText(p: number): string {
	if (p <= 0) return '0%';
	if (p < 1) return '<1%';
	return `${Math.round(p)}%`;
}

const OS: Record<string, string> = { windows: 'Windows', macos: 'macOS', linux: 'Linux' };
export const osName = (os: string) => OS[os] ?? os;

/** "2026-11-26" → "Nov 26". Parsed as a calendar date so the viewer's timezone cannot shift it. */
export function shortDate(iso: string): string {
	const [y, m, d] = iso.split('-').map(Number);
	return new Date(y, m - 1, d).toLocaleDateString('en-US', { month: 'short', day: 'numeric' });
}

export function longDate(iso: string): string {
	const [y, m, d] = iso.split('-').map(Number);
	return new Date(y, m - 1, d).toLocaleDateString('en-US', { weekday: 'long', month: 'long', day: 'numeric' });
}

export const unixDate = (ts: number) => new Date(ts * 1000).toLocaleDateString('en-US', { month: 'short', day: 'numeric', year: 'numeric' });

/** A folder whose name is only a code, as scratch checkouts often are: a long run of hex digits, or a UUID. */
const CODE_NAME = /^(?=.*\d)(?=.*[a-f])(?:[0-9a-f]{12,}|[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12})$/;

/** The name shown for a project: "" is "No project", and a folder named by a code is called what it is. */
export const projectName = (name: string) => (name === '' ? 'No project' : CODE_NAME.test(name) ? `Unnamed folder ${name.slice(0, 4)}` : name);
/** The name shown for a language, editor or system the tracker did not report. */
export const unreported = (name: string) => (name === '' ? 'Not reported' : name);
export const systemName = (os: string) => (os === '' ? 'Not reported' : osName(os));

export interface KindInfo {
	label: string;
	note: string;
	group: 'observed' | 'estimated' | 'joined' | 'other';
}

/** What each kind of counted time means. `note` says what the kind is, not why a particular stretch was counted. */
export const CLASSES: Record<ClassId, KindInfo> = {
	interaction: { label: 'Observed interaction', group: 'observed', note: 'Observed keyboard or pointer input in an agent window or another foreground surface linked to the project.' },
	docs: { label: 'Documentation', group: 'observed', note: 'Observed interaction in a recognized documentation window.' },
	editing: { label: 'Editing', group: 'observed', note: 'There was evidence that you edited files yourself.' },
	testing: { label: 'Testing', group: 'observed', note: 'Time in a testing window.' },
	terminal: { label: 'Terminal', group: 'observed', note: 'Time in a terminal window.' },
	typing: { label: 'Writing prompts', group: 'estimated', note: "Estimated from the prompt's word count at an assumed 35 words a minute." },
	reading: { label: 'Reading replies', group: 'estimated', note: 'Estimated for what the agent showed you, at an assumed 230 words a minute, while you were there or before you answered.' },
	bridge: { label: 'Short gaps', group: 'joined', note: 'Counted under older rules: a gap joined between two moments in one project.' },
	trip: { label: 'Short trips', group: 'joined', note: 'A short visit to another window between two counted moments in one project.' },
	other: { label: 'Other', group: 'other', note: 'Counted by the rule.' }
};

export const KIND_GROUPS: Record<KindInfo['group'], string> = {
	observed: 'Observed',
	estimated: 'Estimated',
	joined: 'Short gaps',
	other: 'Other'
};

/** API responses can contain kinds added by a newer server than this client. */
export function kindInfo(id: string): KindInfo {
	return Object.hasOwn(CLASSES, id) ? CLASSES[id as ClassId] : CLASSES.other;
}
