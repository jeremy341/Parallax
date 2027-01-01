/** What the app keeps on this computer beside the tracker's report (src-tauri). Nothing of it is sent anywhere. */

/** The app's own notification, off until turned on. */
export type AlertPrefs = { stopped: boolean };

export type PauseShortcut = { shortcut: string | null; duration: 'half_hour' | 'hour' | 'tomorrow'; choices: string[]; problem: string | null };

/** A sped-up video of what a reviewer would get of a kept recording. */
export type Timelapse = { id: string; speed: number; seconds: number; bytes: number; path: string };
