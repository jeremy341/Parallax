/** What the app keeps on this computer beside the tracker's report (src-tauri). Nothing of it is sent anywhere. */

export type Snapshot = {
	id: string;
	/** Unix milliseconds */
	at_ms: number;
	project: string | null;
	branch: string | null;
	/** The short id and the subject of the newest commit. */
	commit: string | null;
	subject: string | null;
	note: string;
	kind: 'screen' | 'window';
	app: string | null;
	width: number;
	height: number;
	file: 'png' | 'jpg';
};

export type SnapshotSettings = {
	/** One of `keys`, or null while it is off. */
	shortcut: string | null;
	/** What the shortcut takes. */
	takes: 'front' | 'screen';
	intro_seen: boolean;
	/** Why the shortcut does not work. */
	problem: string | null;
	folder: string;
	keys: string[];
};

export type TimerMode = 'countdown' | 'pomodoro' | 'up';
export type TimerPhase = 'focus' | 'break' | 'long_break';

/** Lengths in minutes. `hint` asks for a notice when a game, video or social window is in front in a focus block. */
export type TimerLengths = { countdown_min: number; focus_min: number; break_min: number; long_break_min: number; long_every: number; hint: boolean };

export type FocusDay = { date: string; focus_s: number; blocks: number };

export type TimerState = {
	/** null while it is off */
	mode: TimerMode | null;
	phase: TimerPhase;
	running: boolean;
	paused: boolean;
	rounds: number;
	elapsed_ms: number;
	/** null while counting up */
	target_ms: number | null;
	lengths: TimerLengths;
	today: FocusDay;
	/** Newest first */
	history: FocusDay[];
};

/** The app's own notifications, all off until turned on. */
export type AlertPrefs = {
	target: boolean;
	target_min: number;
	breaks: boolean;
	break_after_min: number;
	summary: boolean;
	/** 0 to 23 */
	summary_hour: number;
	stopped: boolean;
};

export type PauseShortcut = { shortcut: string | null; duration: 'half_hour' | 'hour' | 'tomorrow'; choices: string[]; problem: string | null };

/** A note written with `parallax note`. */
export type Note = { id: number; at_ms: number; project: string | null; text: string };
export type Notes = { notes: Note[]; /** those with a known folder */ projects: string[] };

export type SearchKind = 'project' | 'tool' | 'commit' | 'note' | 'snapshot';
export type SearchHit = { kind: SearchKind; date: string; at_ms: number | null; project: string | null; text: string; detail: string | null };
export type SearchQuery = { text: string; project: string | null; from: string | null; to: string | null };
export type SearchFound = { /** newest first, at most 200 */ hits: SearchHit[]; total: number; projects: string[]; first_day: string | null };

/** A sped-up video of what a reviewer would get of a kept recording. */
export type Timelapse = { id: string; speed: number; seconds: number; bytes: number; path: string };
