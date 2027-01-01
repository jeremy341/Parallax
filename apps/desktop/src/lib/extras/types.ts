/** What the app keeps on this computer beside the tracker's report (src-tauri). Nothing of it is sent anywhere. */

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

/** A sped-up video of what a reviewer would get of a kept recording. */
export type Timelapse = { id: string; speed: number; seconds: number; bytes: number; path: string };
