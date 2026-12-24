/** The words and small sums of the Recording page. Pure functions, no state. */
import type { Cover, Gap, Recording, RecordingEnd, RecordingStatus, Stretch, Surface } from './types';

/** What the settings offer (settings.rs). */
export const LENGTHS = [5, 15, 30];
export const SHORTCUTS = ['Ctrl+Alt+F10', 'Ctrl+Shift+F9', 'Alt+F10'];

export const GAP_WORDS: Record<Gap, string> = {
  asleep: 'The computer was asleep',
  stalled: 'The app could not take a picture in time',
  locked: 'The computer was locked or showed a Windows security prompt',
  hidden: 'The window was minimized or hidden',
  blocked: 'The window does not allow being captured',
  not_responding: 'The window was not responding',
  screen_missing: 'The screen was disconnected',
  blank: 'The picture came back blank',
  failed: 'Windows did not return a picture',
  private: 'An app that is never captured was open there',
  lost: 'The picture was taken, but its file is missing or cut short'
};

export const END_WORDS: Record<RecordingEnd, string> = {
  user: 'Ended when you turned capture off',
  window_closed: 'Ended when the window was closed',
  storage_full: 'Ended because the space for recordings was full',
  write_failed: 'Ended because it could not be saved to the disk',
  app_quit: 'Ended when Parallax was closed',
  interrupted: 'Cut off: the app or the computer stopped without warning',
  damaged: 'Damaged: what was captured cannot be read'
};

const COVER_WORDS: Partial<Record<Cover, string>> = {
  captured: 'Captured',
  paused: 'Paused',
  edge: 'Between a picture and a pause or stop',
  dropped: 'Deleted since'
};

export const coverWords = (cover: Cover): string => COVER_WORDS[cover] ?? GAP_WORDS[cover as Gap];

/** Why there is no picture right now. Names the app that is in the way, so that it can be closed. */
export function gapWords(status: RecordingStatus, gap: Gap): string {
  const app = status.active?.private_app;
  return gap === 'private' && app ? `${app} is open there and is never captured` : GAP_WORDS[gap];
}

/** Sessions about to be deleted, or null. `date` turns unix milliseconds into words. */
export function expiringWords(status: RecordingStatus, date: (ms: number) => string): string | null {
  const soon = status.expiring;
  if (!soon) return null;
  return soon.count === 1
    ? `A kept session is deleted on ${date(soon.next_at)}. Keep it in the list below if you need it.`
    : `${soon.count} kept sessions are deleted within a day, the first on ${date(soon.next_at)}. Keep them in the list below if you need them.`;
}

/** What leaving apps out cannot promise. Every line is true of src-tauri/src/recorder/windows.rs and private.rs. */
export const EXCLUSION_LIMITS = [
  'Apps are known by the name of their program. A website is not an app: Discord in a browser is part of that browser.',
  'An excluded app that is open behind other windows stops the pictures too, because what shines through cannot be told. Minimize it to go on.',
  'Notifications, the taskbar and previews of windows belong to Windows and are captured with the screen.',
  'Capturing a single window is safer than capturing a screen: nothing else is in the picture.'
];

/** 754000 → "12:34", 3754000 → "1:02:34". */
export function stopwatch(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  const two = (n: number) => String(n).padStart(2, '0');
  const h = Math.floor(total / 3600);
  const rest = `${two(Math.floor((total % 3600) / 60))}:${two(total % 60)}`;
  return h ? `${h}:${rest}` : rest.replace(/^0/, '');
}

/** 12_400_000 → "12 MB". Decimal units, as the limit is stated in. */
export function fileSize(bytes: number): string {
  if (bytes >= 1e9) return `${(bytes / 1e9).toFixed(1).replace(/\.0$/, '')} GB`;
  if (bytes >= 1e6) return `${Math.round(bytes / 1e6)} MB`;
  return bytes > 0 ? `${Math.max(1, Math.round(bytes / 1e3))} KB` : '0 MB';
}

export const surfaceName = (s: Surface | null): string => (s ? s.name : 'Unknown');

/** What a kept recording is, in a few words. */
export function kindWords(r: Pick<Recording, 'kind' | 'projects'>): string {
  if (r.kind === 'clip') return 'Saved clip';
  if (r.kind === 'manual') return 'Kept by you';
  return r.projects.length ? `Session on ${listed(r.projects)}` : 'Project session';
}

export const listed = (names: string[]): string =>
  names.length < 2 ? (names[0] ?? '') : names.length < 4 ? `${names.slice(0, -1).join(', ')} and ${names.at(-1)}` : `${names[0]} and ${names.length - 1} more`;

/** What is being kept this moment, or null. */
export function keepingWords(status: RecordingStatus): string | null {
  const keeping = status.active?.keeping ?? [];
  if (keeping.some((k) => k.kind === 'manual')) return 'Keeping everything from now on';
  const session = keeping.find((k) => k.kind === 'session');
  return session ? `Keeping the session on ${listed(session.projects)}` : null;
}

/** How often there is a picture. The recorder says it, so the pages never have a number of their own. */
export const pictureEvery = (interval_ms: number): string => (interval_ms === 1000 ? 'about every second' : `about every ${interval_ms / 1000} seconds`);

export const minutes = (n: number): string => (n === 1 ? 'minute' : `${n} minutes`);

/** Why nothing is being captured this moment, although the buffer is on. `since` is ms since `status` arrived. */
export function gapNow(status: RecordingStatus, since: number): Gap | null {
  const a = status.active;
  if (!a || a.paused) return null;
  if (a.missing) return a.missing;
  // A picture that is long overdue: say so before the recorder itself gets to run again.
  return a.since_frame_ms !== null && a.since_frame_ms + since > status.interval_ms * 1.5 ? 'stalled' : null;
}

/** Captured time in the buffer. It runs on between two pictures, never further than the next one is due, and never past
 *  the length of the buffer: what is older is about to go. */
export function bufferedNow(status: RecordingStatus, since: number): number {
  const last = status.active?.since_frame_ms ?? null;
  const run = last === null ? 0 : Math.min(last + since, status.interval_ms);
  return Math.min(status.buffered_ms + run, status.settings.buffer_min * 60_000);
}

/** Stretches the recording has no picture for, other than the few seconds around a pause or stop. */
export const gaps = (stretches: Stretch[]): Stretch[] => stretches.filter((s) => s.cover !== 'captured' && s.cover !== 'edge');

/** The gaps a viewer skips over between two frames. */
export const gapsBetween = (stretches: Stretch[], from: number, to: number): Stretch[] =>
  gaps(stretches).filter((s) => s.from_ms >= from && s.to_ms <= to);
