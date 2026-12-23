/** The words and small sums of the Recording page. Pure functions, no state. */
import type { Cover, Gap, RecordingEnd, RecordingStatus, Segment, Surface } from './types';

export const GAP_WORDS: Record<Gap, string> = {
  asleep: 'The computer was asleep',
  stalled: 'The app could not take a picture in time',
  locked: 'The computer was locked or showed a Windows security prompt',
  hidden: 'The window was minimized or hidden',
  blocked: 'The window does not allow being captured',
  not_responding: 'The window was not responding',
  screen_missing: 'The screen was disconnected',
  blank: 'The picture came back blank',
  failed: 'Windows did not return a picture'
};

export const END_WORDS: Record<RecordingEnd, string> = {
  user: 'Stopped by you',
  window_closed: 'Ended when the window was closed',
  storage_full: 'Ended because the space for recordings was full',
  write_failed: 'Ended because it could not be saved to the disk',
  app_quit: 'Ended when Parallax was closed',
  interrupted: 'Cut off: the app or the computer stopped without warning',
  damaged: 'Damaged: what was captured cannot be read'
};

export const coverWords = (cover: Cover): string =>
  cover === 'captured' ? 'Captured' : cover === 'paused' ? 'Paused' : cover === 'edge' ? 'Between a picture and a pause or stop' : GAP_WORDS[cover];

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

/** Why nothing is being captured this moment, although the recording is on. `since` is ms since `status` arrived. */
export function gapNow(status: RecordingStatus, since: number): Gap | null {
  const a = status.active;
  if (!a || a.paused_by) return null;
  if (a.missing) return a.missing;
  // A picture that is long overdue: say so before the recorder itself gets to run again.
  return a.since_frame_ms !== null && a.since_frame_ms + since > status.interval_ms * 1.5 ? 'stalled' : null;
}

/** Captured time so far. It runs on between two pictures, and never further than the next one is due. */
export function capturedNow(status: RecordingStatus, since: number): number {
  const a = status.active;
  if (!a) return 0;
  const run = a.since_frame_ms === null ? 0 : Math.min(a.since_frame_ms + since, status.interval_ms);
  return a.captured_ms + run;
}

/** Stretches the recording has no picture for, other than the few seconds around a pause or stop. */
export const gaps = (segments: Segment[]): Segment[] => segments.filter((s) => s.cover !== 'captured' && s.cover !== 'edge');

/** The gaps a viewer skips over between two frames. */
export const gapsBetween = (segments: Segment[], from: number, to: number): Segment[] =>
  gaps(segments).filter((s) => s.from_ms >= from && s.to_ms <= to);
