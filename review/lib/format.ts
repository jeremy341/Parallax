export function hours(secs: number | null | undefined): string {
  if (secs === null || secs === undefined) return "-";
  const minutes = Math.round(secs / 60);
  const h = Math.floor(minutes / 60);
  const m = minutes % 60;
  if (!h) return `${m}m`;
  return m ? `${h}h ${m}m` : `${h}h`;
}

export function since(ms: number, now = Date.now()): string {
  const minutes = Math.max(0, Math.floor((now - ms) / 60_000));
  if (minutes < 60) return `${minutes}m`;
  if (minutes < 1440) return `${Math.floor(minutes / 60)}h`;
  return `${Math.floor(minutes / 1440)}d`;
}

export const date = (ms: number) => new Date(ms).toLocaleDateString("en-GB", { day: "numeric", month: "short", year: "numeric", timeZone: "UTC" });

export const count = (n: number) => n.toLocaleString("en-US");

/** A person by username: their display name when the team knows it, else @username. */
export function who(username: string, names: Record<string, string> = {}): string {
  // The history names these two when nobody signed in did it, and the server this one.
  if (username === "program") return "The program";
  if (username === "server") return "Parallax";
  if (username === "deleted account") return "A deleted account";
  return names[username] || `@${username}`;
}
