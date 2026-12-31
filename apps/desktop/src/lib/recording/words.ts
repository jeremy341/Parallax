/** The words and small sums of the Recording page. Pure functions, no state. */
import type { Area, Cover, Edited, Gap, LeftOut, Recording, RecordingEnd, RecordingStatus, Stretch, Surface, TimeRange } from './types';

/** What the settings offer (settings.rs). */
export const LENGTHS = [5, 15, 30, 60];
export const SHORTCUTS = ['Ctrl+Alt+F10', 'Ctrl+Shift+F9', 'Alt+F10'];

export const GAP_WORDS: Record<Gap, string> = {
  asleep: 'The computer was asleep',
  stalled: 'The app could not take a picture in time',
  locked: 'The computer was locked or showed a security prompt',
  hidden: 'The window was minimized or hidden',
  blocked: 'The window does not allow being captured',
  not_responding: 'The window was not responding',
  screen_missing: 'The screen was disconnected',
  blank: 'The picture came back blank',
  failed: 'The system did not return a picture',
  private: 'Something that is never captured was on the screen',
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

type System = RecordingStatus['system'];

const BY_NAME = 'Apps are known by the name of their program. A website is not an app: Discord in a browser is part of that browser.';
const BEHIND = 'An excluded app that is open behind other windows stops the pictures too, because what shines through cannot be told. Minimize it to go on.';
const SILENT = 'Firefox set to be private at all times is known only by the words in its title. Opera, Vivaldi and Arc may not say that a window is private.';
const ONE_WINDOW = 'Capturing a single window is safer than capturing a screen: nothing else is in the picture.';

/** What leaving apps out cannot promise. Every line is true of private.rs and the file of that system in src-tauri/src/recorder. */
export const EXCLUSION_LIMITS: Record<System, string[]> = {
  windows: [
    BY_NAME,
    BEHIND,
    'Windows notifications and previews of windows are recognized by how Windows 11 draws them now, so an update to Windows can change that.',
    'The taskbar itself is captured, with the names, icons and badges it shows.',
    SILENT,
    ONE_WINDOW
  ],
  linux: [
    BY_NAME,
    BEHIND,
    'Notifications are recognized when they are windows of their own that say what they are. Some desktops draw them without a window, so with those only single windows can be captured.',
    'Panels and docks are captured, with what they show. So is the small recording indicator.',
    'A program on another computer, shown here through SSH, is known only by what its window says about itself.',
    'A program that draws nothing where its window has just grown can keep, inside it, what was on the screen there.',
    'While another program holds the keyboard, as an open menu or a full-screen game does, no picture is taken.',
    SILENT,
    ONE_WINDOW
  ],
  macos: [
    BY_NAME,
    BEHIND,
    'Notifications, the Dock and the icons in the menu bar are left out of pictures.',
    'Safari and Chrome may not say that a window is private: exclude the whole browser.',
    SILENT,
    ONE_WINDOW
  ]
};

/** The sentence above the list, about what stops pictures besides the apps in it. */
export const NOTIFICATION_WORDS: Record<System, string> = {
  windows: 'A Windows notification or a preview from the taskbar stops pictures while it shows.',
  linux: 'A notification stops pictures of its screen while it shows.',
  macos: 'Notifications are left out of the picture.'
};

/** Who holds the key of the recordings, and what loses it. */
export const SEALED_WORDS: Record<System, string> = {
  windows: 'are encrypted by Windows for your account. Another account, or someone with only the disk, cannot open them. Programs you run yourself can. Resetting your Windows password from outside makes them unreadable for good.',
  linux: 'are encrypted with a key that only your keyring holds. Another account, or someone with only the disk, cannot open them. Programs you run yourself can. Losing the key, or the keyring, makes them unreadable for good.',
  macos: 'are encrypted with a key that only your keychain holds. Another account, or someone with only the disk, cannot open them. Programs you run yourself can. Losing the key, or the keychain, makes them unreadable for good.'
};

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


export const LEFT_OUT_WORDS: Record<LeftOut, string> = {
  cut: 'This picture is cut. A reviewer does not get it',
  covered: 'A reviewer does not get this picture: the covered areas leave nothing to see, or were drawn on a picture of another size. Its time is cut',
  alone: 'A reviewer does not get this picture: no picture next to it stays, so it shows no captured time'
};

export const plural = (n: number, one: string): string => `${n} ${one}${n === 1 ? '' : 's'}`;

/** "10:01:10" */
export const timeOfDay = (ms: number): string => new Date(ms).toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit', second: '2-digit' });

export const rangeWords = (r: TimeRange): string => {
  const [from, to] = [timeOfDay(r.start_ms), timeOfDay(r.end_ms)];
  return from === to ? from : `${from} to ${to}`;
};

/** The time of the pictures from one to another, whichever is first. The last one is in it. */
export function pictureRange(times: number[], a: number, b: number): TimeRange {
  return { start_ms: times[Math.min(a, b)], end_ms: times[Math.max(a, b)] + 1 };
}

/** Which picture is closest to a moment. */
export function nearest(times: number[], at: number): number {
  return times.reduce((best, t, i) => (Math.abs(t - at) < Math.abs(times[best] - at) ? i : best), 0);
}

/** A part of the timeline. `skip`: too short to tell about, the seconds around a pause or stop. */
export type Block = { range: TimeRange; kind: 'yes' | 'no' | 'cut'; words: string; skip?: boolean };

const block = (range: TimeRange, cover: Cover): Block => ({ range, kind: cover === 'captured' ? 'yes' : 'no', words: coverWords(cover), skip: cover === 'edge' });

/** The user's own recording. What their cuts take is on top of it. Deleted pictures of a cut are not a gap of their own. */
export function ownBlocks(stretches: Stretch[], base: number, cuts: TimeRange[]): Block[] {
  const isDeleted = (s: Stretch) => s.cover === 'lost' && cuts.some((c) => c.start_ms <= base + s.from_ms && base + s.to_ms <= c.end_ms);
  const own = stretches.filter((s) => !isDeleted(s)).map((s) => block({ start_ms: base + s.from_ms, end_ms: base + s.to_ms }, s.cover));
  return [...own, ...cuts.map((range): Block => ({ range, kind: 'cut', words: 'Cut' }))];
}

/** What a reviewer gets, from the review alone. */
export function reviewBlocks(review: Edited['review']): Block[] {
  const blocks = [
    ...review.covered.map((range) => block(range, 'captured')),
    ...review.gaps.map((g) => block(g.range, g.reason)),
    ...review.cuts.map((range): Block => ({ range, kind: 'cut', words: 'Cut' }))
  ];
  return blocks.sort((a, b) => a.range.start_ms - b.range.start_ms);
}

/** What a viewer skips over between two pictures. */
export const skippedBlocks = (blocks: Block[], from: number, to: number): Block[] =>
  blocks.filter((b) => b.kind !== 'yes' && !b.skip && b.range.start_ms >= from && b.range.end_ms <= to);

/** The rectangle between two corners, in whole pixels inside the picture. */
export function areaBetween(a: { x: number; y: number }, b: { x: number; y: number }, size: { width: number; height: number }): Area {
  const side = (p: number, q: number, whole: number) => {
    const [from, to] = [Math.min(p, q), Math.max(p, q)].map((v) => Math.round(Math.min(whole, Math.max(0, v))));
    return [from, to - from];
  };
  const [x, width] = side(a.x, b.x, size.width);
  const [y, height] = side(a.y, b.y, size.height);
  return { x, y, width, height };
}

/** Arrow keys move an area, with Shift they change its size. It never leaves the picture. */
export function nudge(area: Area, key: string, resize: boolean, size: { width: number; height: number }, step = 16): Area {
  const across = key === 'ArrowLeft' ? -step : key === 'ArrowRight' ? step : 0;
  const down = key === 'ArrowUp' ? -step : key === 'ArrowDown' ? step : 0;
  const clamp = (v: number, low: number, high: number) => Math.min(Math.max(v, low), Math.max(low, high));
  if (resize) {
    return { ...area, width: clamp(area.width + across, step, size.width - area.x), height: clamp(area.height + down, step, size.height - area.y) };
  }
  return { ...area, x: clamp(area.x + across, 0, size.width - area.width), y: clamp(area.y + down, 0, size.height - area.height) };
}
