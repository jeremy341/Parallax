/** What the recorder says (src-tauri/src/recorder). Times ending in `_ms` count from the start of the recording. */

/** Why there is no picture for a stretch that should have had one. */
export type Gap = 'asleep' | 'stalled' | 'locked' | 'hidden' | 'blocked' | 'not_responding' | 'screen_missing' | 'blank' | 'failed' | 'lost';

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
};

/** `clip`: saved out of the buffer. `manual`: "keep everything from now on". `session`: project work the tracker saw. */
export type KeptKind = 'clip' | 'manual' | 'session';

export type RecorderSettings = {
  /** 5, 15 or 30 */
  buffer_min: number;
  /** What the button and the shortcut save; never more than `buffer_min` */
  save_min: number;
  /** One of `SHORTCUTS` in words.ts; null when it is off */
  shortcut: string | null;
  keep_sessions: boolean;
};

export type RecordingStatus = {
  /** Grows with every status. An answer with a lower one is out of date. */
  rev: number;
  supported: boolean;
  /** Set while the buffer is on, paused or not. */
  active: {
    id: string;
    surface: Surface;
    /** unix milliseconds */
    started_at: number;
    paused: boolean;
    missing: Gap | null;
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

export type Playback = {
  recording: Recording;
  frames: { n: number; t_ms: number }[];
  stretches: Stretch[];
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
