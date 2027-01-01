// What the status bar says, from parallaxd's `/v1/today`.

export interface Today {
  secs: number;
  paused_until?: number | null;
  tracking_off?: boolean;
  folder?: { project: string; secs: number } | null;
}

export function duration(secs: number): string {
  const minutes = Math.round((Number.isFinite(secs) ? Math.max(0, secs) : 0) / 60);
  const h = Math.floor(minutes / 60);
  return h === 0 ? `${minutes % 60}m` : `${h}h ${String(minutes % 60).padStart(2, '0')}m`;
}

export function statusBar(today: Today, now = Date.now()): { text: string; tooltip: string } {
  if (today.tracking_off) return { text: '$(circle-slash) Parallax off', tooltip: 'Parallax tracking is off on this computer' };
  const paused = (today.paused_until ?? 0) * 1000 > now;
  const lines = [`Counted today on this computer: ${duration(today.secs)}`];
  if (today.folder) lines.push(`${today.folder.project}: ${duration(today.folder.secs)}`);
  if (paused) {
    const until = new Date((today.paused_until as number) * 1000);
    lines.push(`Paused until ${until.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}`);
  }
  return { text: `${paused ? '$(debug-pause)' : '$(clock)'} ${duration(today.secs)}`, tooltip: lines.join('\n') };
}

/** The dashboard of the server the computer is linked to. */
export function dashboardUrl(server: unknown): string {
  try {
    const url = new URL(String(server));
    if (url.protocol === 'https:' || url.protocol === 'http:') return `${url.origin}/app/`;
  } catch {
  }
  return 'https://parallax.dino.icu/app/';
}
