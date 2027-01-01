// Counted time by computer, as /api/app/computers/time gives it. Each computer's figure is what that computer saw, so
// two working at once both have it and only the total counts it once.

export interface ComputerTimeData {
  computers: { id: number; name: string; os: string }[];
  days: { date: string; total_s: number; computers_s: number[] }[];
}

/** Each computer's seconds and the total over the last `days` days, today included. */
export function lastDays(data: ComputerTimeData, days: number) {
  const shown = data.days.slice(-days);
  const total_s = shown.reduce((sum, d) => sum + d.total_s, 0);
  const rows = data.computers
    .map((c, i) => ({ key: String(c.id), label: c.name || "Unnamed computer", value: shown.reduce((sum, d) => sum + (d.computers_s[i] ?? 0), 0) }))
    .filter((r) => r.value > 0)
    .sort((a, b) => b.value - a.value);
  return { total_s, rows };
}
