// The browser's stand-in for the focus timer. It runs while the page is open and its history is made up.
import { addDays, iso } from '../data/analytics';
import { mockState } from '../data/local-mock';
import type { TimerLengths, TimerMode, TimerPhase, TimerState } from './types';

let lengths: TimerLengths = { countdown_min: 25, focus_min: 25, break_min: 5, long_break_min: 15, long_every: 4, hint: false };
let run: { mode: TimerMode; phase: TimerPhase; held: number; since: number | null; rounds: number } | null = null;
let started = false;

const target = () =>
	!run || run.mode === 'up'
		? null
		: (run.mode === 'countdown' ? lengths.countdown_min : run.phase === 'focus' ? lengths.focus_min : run.phase === 'break' ? lengths.break_min : lengths.long_break_min) * 60_000;

const elapsed = () => (run ? run.held + (run.since === null ? 0 : Date.now() - run.since) : 0);

function history() {
	const empty = mockState() === 'empty' || mockState() === 'local-empty';
	if (empty) return [];
	return [0, 1, 2, 4, 5, 6, 8, 9].map((ago) => ({ date: iso(addDays(new Date(), -ago)), focus_s: 1500 * (1 + ((ago * 3) % 5)), blocks: 1 + ((ago * 3) % 5) }));
}

function state(): TimerState {
	if (!started) {
		started = true;
		// `?timer=running` shows a block in progress.
		if (typeof location !== 'undefined' && new URLSearchParams(location.search).get('timer') === 'running') run = { mode: 'pomodoro', phase: 'focus', held: 9 * 60_000 + 18_000, since: Date.now(), rounds: 1 };
	}
	const rows = history();
	return {
		mode: run?.mode ?? null,
		phase: run?.phase ?? 'focus',
		running: run !== null && run.since !== null,
		paused: run !== null && run.since === null,
		rounds: run?.rounds ?? 0,
		elapsed_ms: elapsed(),
		target_ms: target(),
		lengths,
		today: rows[0] ?? { date: iso(new Date()), focus_s: 0, blocks: 0 },
		history: rows
	};
}

export const mockTimer = {
	state: async () => state(),
	start: async (mode: TimerMode) => {
		run = { mode, phase: 'focus', held: 0, since: Date.now(), rounds: 0 };
		return state();
	},
	pause: async () => {
		if (run) run = { ...run, held: elapsed(), since: null };
		return state();
	},
	resume: async () => {
		if (run && run.since === null) run = { ...run, since: Date.now() };
		return state();
	},
	stop: async () => {
		run = null;
		return state();
	},
	skip: async () => {
		if (run && run.phase !== 'focus') run = { ...run, phase: 'focus', held: 0, since: Date.now() };
		return state();
	},
	setLengths: async (next: TimerLengths) => {
		lengths = next;
		return state();
	}
};
