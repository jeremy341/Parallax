import { USUAL_WEEKS } from "../analytics";
import type { DayTotal } from "../types";

/**
 * A conservative usual-day fallback for servers that send daily totals but not hourly history.
 * Start at the first observed counted or agent activity so days before a new account's first work
 * are not treated as zero-time days.
 */
export function usualDayFromDays(days: DayTotal[], today: string): { weeks: number; average_s: number; since: string } {
  const byDate = new Map(days.map((day) => [day.date, day]));
  const since = days.find((day) => day.counted_s > 0 || day.agent_s > 0)?.date ?? today;
  const reference = new Date(`${today}T00:00:00.000Z`);
  let weeks = 0;
  let sum = 0;

  for (let week = 1; week <= USUAL_WEEKS; week++) {
    const prior = new Date(reference);
    prior.setUTCDate(prior.getUTCDate() - 7 * week);
    const date = prior.toISOString().slice(0, 10);
    if (date < since) break;
    const day = byDate.get(date);
    if (!day) break;
    weeks++;
    sum += day.counted_s;
  }

  return { weeks, average_s: weeks ? sum / weeks : 0, since };
}
