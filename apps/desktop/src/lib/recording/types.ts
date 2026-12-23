/** What the recorder says (src-tauri/src/recorder). Times ending in `_ms` count from the start of the recording. */

/** Why there is no picture for a stretch that should have had one. */
export type Gap = 'asleep' | 'stalled' | 'locked' | 'hidden' | 'blocked' | 'not_responding' | 'screen_missing' | 'blank' | 'failed';

/** `edge`: before the first frame, or between the last one and a pause or stop. */
export type Cover = 'captured' | 'paused' | 'edge' | Gap;

export type RecordingEnd = 'user' | 'window_closed' | 'storage_full' | 'write_failed' | 'app_quit' | 'interrupted' | 'damaged';

export type Surface = { kind: 'screen' | 'window'; name: string; app: string | null };

export type RecordingSource = Surface & {
  id: string;
  width: number;
  height: number;
  primary: boolean;
  minimized: boolean;
};

export type RecordingStatus = {
  /** Grows with every status. An answer with a lower one is out of date. */
  rev: number;
  supported: boolean;
  active: {
    id: string;
    surface: Surface;
    /** unix milliseconds */
    started_at: number;
    /** `auto`: nothing could be captured for ten minutes */
    paused_by: 'user' | 'auto' | null;
    missing: Gap | null;
    frames: number;
    captured_ms: number;
    since_frame_ms: number | null;
  } | null;
  /** Set when a recording ended without the user stopping it, until they dismiss it. */
  ended: { id: string; reason: RecordingEnd; frames: number } | null;
  used_bytes: number;
  limit_bytes: number;
  interval_ms: number;
  folder: string;
};

export type Recording = {
  id: string;
  /** unix milliseconds; null when the log cannot be read */
  started_at: number | null;
  surface: Surface | null;
  frames: number;
  length_ms: number;
  captured_ms: number;
  bytes: number;
  end: RecordingEnd;
};

export type Segment = { from_ms: number; to_ms: number; cover: Cover };

export type Playback = {
  recording: Recording;
  frames: { n: number; t_ms: number }[];
  segments: Segment[];
};
