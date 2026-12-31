/** What the recorder says (src-tauri/src/recorder). Times ending in `_ms` count from the start of the recording. */

/** Why there is no picture for a stretch that should have had one. */
export type Gap = 'asleep' | 'stalled' | 'locked' | 'hidden' | 'blocked' | 'not_responding' | 'screen_missing' | 'blank' | 'failed' | 'private' | 'lost';

/** `edge`: before the first picture, or between the last one and a pause or stop. `dropped`: captured, but deleted since. */
export type Cover = 'captured' | 'paused' | 'edge' | 'dropped' | Gap;

export type RecordingEnd = 'user' | 'window_closed' | 'storage_full' | 'write_failed' | 'app_quit' | 'interrupted' | 'damaged';

export type Surface = { kind: 'screen' | 'window'; name: string; app: string | null };

export type RecordingSource = Surface & {
  id: string;
  width: number;
  height: number;
  primary: boolean;
  minimized: boolean;
  /** An app that is never captured, or a private browser window. It cannot be picked. */
  excluded: boolean;
};

/** `clip`: saved out of the buffer. `manual`: "keep everything from now on". `session`: project work the tracker saw. */
export type KeptKind = 'clip' | 'manual' | 'session';

export type RecorderSettings = {
  /** 5, 15, 30 or 60 */
  buffer_min: number;
  /** What the button and the shortcut save; never more than `buffer_min` */
  save_min: number;
  /** One of `SHORTCUTS` in words.ts; null when it is off */
  shortcut: string | null;
  keep_sessions: boolean;
  /** Programs that are never captured, by name without ".exe" */
  exclude_apps: string[];
};

export type RecordingStatus = {
  /** Grows with every status. An answer with a lower one is out of date. */
  rev: number;
  supported: boolean;
  /** For the words that differ between systems. */
  system: 'windows' | 'linux' | 'macos';
  /** Why nothing can be recorded here, when `supported` is false. */
  unavailable: string | null;
  /** Why whole screens cannot be recorded here, although windows can. */
  screens_off: string | null;
  /** Why what is on the disk cannot be opened right now, so that it is not listed. */
  sealed_away: string | null;
  /** Set while the buffer is on, paused or not. */
  active: {
    id: string;
    surface: Surface;
    /** unix milliseconds */
    started_at: number;
    paused: boolean;
    missing: Gap | null;
    /** Which app is in the way while `missing` is `private` */
    private_app: string | null;
    frames: number;
    since_frame_ms: number | null;
    /** What is kept while it happens. */
    keeping: { kind: KeptKind; projects: string[] }[];
  } | null;
  /** Why capture ended without the user turning it off, until they dismiss it. */
  ended: RecordingEnd | null;
  /** Captured time in the buffer, also after it was turned off, until it is too old. */
  buffered_ms: number;
  /** How the last request to save went. `count` grows with every request. */
  saved: { count: number; captured_ms: number; problem: string | null } | null;
  /** Changes whenever the list of kept recordings does. */
  kept_rev: number;
  used_bytes: number;
  limit_bytes: number;
  interval_ms: number;
  folder: string;
  settings: RecorderSettings;
  /** Kept sessions that are deleted within a day. `next_at`: when the first one goes, unix milliseconds */
  expiring: { count: number; next_at: number } | null;
  shortcut_problem: string | null;
};

/** Something kept. */
export type Recording = {
  id: string;
  kind: KeptKind;
  projects: string[];
  /** unix milliseconds; null when the footage cannot be read */
  started_at: number | null;
  surface: Surface | null;
  frames: number;
  length_ms: number;
  captured_ms: number;
  bytes: number;
  /** unix milliseconds; null when it stays until it is deleted */
  expires_at: number | null;
  /** More is still being added. */
  ongoing: boolean;
  /** Set when capture itself ended there. */
  end: RecordingEnd | null;
};

export type Stretch = { from_ms: number; to_ms: number; cover: Cover };

/** Why a picture was taken at that moment. `context`: another window came to the front, or the captured one came back. */
export type Why = 'interval' | 'start' | 'resume' | 'session' | 'context' | 'save' | 'end';

/** Everything after `t_ms` is missing for footage from before it was written down. */
export type Frame = {
  n: number;
  t_ms: number;
  /** What the clock of the computer said, unix milliseconds. `t_ms` is the one to count with. */
  wall_ms?: number;
  /** The pixels were read between `t_ms` and this long after it. */
  took_ms?: number;
  why?: Why;
  /** `sha256:` and the hash of the picture file that `recording_frame` returns */
  digest?: string;
  /** How much of a captured window was visible on the screen, in percent; null for a whole screen */
  visible?: number | null;
  /** A window on the screen refuses to be captured, so its place is black or shows what is behind it. */
  withheld?: boolean;
};

/** Where the footage is from. A picture was taken at `mono_ms + offset_ms + t_ms` on the running clock of the computer. */
export type FootageSource = {
  capture_id: string;
  offset_ms: number;
  device_id: string;
  /** `mono_ms` values only compare under the same one. */
  boot_id: string;
  surface_id: string;
  mono_ms: number;
  interval_ms: number;
  /** From `t_ms` on it was `wall_ms`. More than one if the clock of the computer was set meanwhile. */
  clocks: { t_ms: number; revision: number; wall_ms: number }[];
};

/** With `captured_ms` the first three add up to the length. */
export type Health = {
  paused_ms: number;
  edge_ms: number;
  missing_ms: number;
  longest_gap_ms: number;
  slowest_ms: number;
  /** Pictures of a window that was less than half visible */
  covered: number;
  /** Pictures in which a window that refuses capture was left out */
  withheld: number;
};

export type Playback = {
  recording: Recording;
  frames: Frame[];
  stretches: Stretch[];
  /** null for footage from before this was written down */
  source?: FootageSource | null;
  health?: Health;
};

/** Unix milliseconds of the moment on the screen, never of the playback. `end_ms` is the first moment after it. */
export type TimeRange = { start_ms: number; end_ms: number };

/** Time the user made private. `deleted`: its pictures no longer exist, so it cannot be undone. */
export type Cut = { range: TimeRange; deleted: boolean };

/** An area that is painted over, in pixels of a picture that is `of_width` × `of_height`. */
export type Mask = { range: TimeRange; x: number; y: number; width: number; height: number; of_width: number; of_height: number };

/** Everything a reviewer would get. Pictures are known by their time only. */
export type Review = {
  span: TimeRange;
  pictures: { at_ms: number; width: number; height: number }[];
  /** Captured time that is left. Not counted time. */
  covered: TimeRange[];
  covered_ms: number;
  cuts: TimeRange[];
  masks: Mask[];
  gaps: { range: TimeRange; reason: Cover }[];
};

/** `covered`: nothing is left to see, or an area was drawn on another size. `alone`: no picture beside it stays. */
export type LeftOut = 'cut' | 'covered' | 'alone';

/** The user's edits as they asked for them, and what they lead to. */
export type Edited = {
  cuts: Cut[];
  masks: Mask[];
  left_out: { n: number; why: LeftOut }[];
  captured_ms: number;
  /** Cut pictures that are still on this computer */
  cut_pictures: number;
  /** The largest part of one picture that is covered, in percent */
  most_covered: number;
  review: Review;
};

/** x, y, width and height in pixels of the picture */
export type Area = { x: number; y: number; width: number; height: number };

export type Change = { do: 'cut' | 'uncut'; range: TimeRange } | ({ do: 'cover'; range: TimeRange; at_ms: number } & Area) | { do: 'uncover'; mask: Mask };
