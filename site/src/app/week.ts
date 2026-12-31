// What is said about a week beside the one before. Only facts that hold: an empty week, a first week and a history
// that begins partway through are each said as they are.
import { fromIso, iso } from "./analytics.ts";
import { duration, shortDate } from "./format.ts";
import type { Week } from "./types";

const shift = (date: string, days: number) => {
  const d = fromIso(date);
  d.setDate(d.getDate() + days);
  return iso(d);
};
const weekday = (date: string) => fromIso(date).toLocaleDateString("en-US", { weekday: "long" });

export function weekNotes(week: Week): string[] {
  const { previous, first_day, from, to, running, compared_days, total } = week;
  if (!previous) {
    if (!first_day || first_day > to) return ["Nothing had been counted by this week, so there is nothing to compare."];
    if (first_day >= from) return ["This is the first week with counted time, so there is nothing to compare it with."];
    return [`Counted time starts on ${shortDate(first_day)}, after the days this would be compared with.`];
  }
  const last = shift(from, compared_days - 1);
  const span = compared_days === 1 ? weekday(from) : `${weekday(from)} to ${weekday(last)}`;
  const notes = [running
    ? `${span} of this week against ${span} of the week before. ${weekday(last)} isn’t over yet.`
    : "The whole week against the whole of the one before."];
  if (first_day && first_day > shift(from, -7)) notes.push(`Counted time starts on ${shortDate(first_day)}, partway through the week before.`);
  // Whole minutes, as both figures are shown.
  const difference = Math.floor(total.counted_s / 60) - Math.floor(previous.counted_s / 60);
  notes.push(difference === 0 ? "The counted time is the same." : `${duration(Math.abs(difference) * 60)} ${difference > 0 ? "more" : "less"} counted.`);
  return notes;
}
