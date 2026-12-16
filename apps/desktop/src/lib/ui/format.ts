/** Small formatting helpers shared by the shell and the pages. Pure functions, no state. */

/** 14832 -> "4h 07m". Under a minute -> "<1m". Negative or non-finite -> "0m". */
export function formatDuration(secs: number | null | undefined): string {
  if (secs == null || !Number.isFinite(secs) || secs <= 0) return '0m';
  const total = Math.floor(secs / 60);
  if (total < 1) return '<1m';
  const h = Math.floor(total / 60);
  const m = total % 60;
  if (h === 0) return `${m}m`;
  return `${h}h ${String(m).padStart(2, '0')}m`;
}

/** Same as formatDuration but split so a big figure can set the unit smaller. */
export function splitDuration(secs: number | null | undefined): { h: string; m: string } {
  const total = secs && Number.isFinite(secs) && secs > 0 ? Math.floor(secs / 60) : 0;
  return { h: String(Math.floor(total / 60)), m: String(total % 60).padStart(2, '0') };
}

/** Unix seconds -> "14:30" in the user's locale and clock style (hours and minutes only). */
export function formatClock(unixSecs: number): string {
  return new Date(unixSecs * 1000).toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit' });
}

/** "14:30", or "tomorrow 06:00" when the moment is not today. */
export function formatUntil(unixSecs: number, now: number = Date.now()): string {
  const d = new Date(unixSecs * 1000);
  const today = new Date(now);
  const sameDay =
    d.getFullYear() === today.getFullYear() && d.getMonth() === today.getMonth() && d.getDate() === today.getDate();
  return sameDay ? formatClock(unixSecs) : `tomorrow ${formatClock(unixSecs)}`;
}

/** Unix seconds -> "just now", "3 min ago", "2 h ago", or a date. */
export function formatAgo(unixSecs: number, now: number = Date.now()): string {
  const diff = Math.max(0, Math.round(now / 1000 - unixSecs));
  if (diff < 45) return 'just now';
  if (diff < 3600) return `${Math.round(diff / 60)} min ago`;
  if (diff < 86_400) return `${Math.round(diff / 3600)} h ago`;
  return new Date(unixSecs * 1000).toLocaleDateString(undefined, { day: 'numeric', month: 'short' });
}
