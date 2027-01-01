// Coding goals: the shapes of /api/app/goals and how a goal is named.
import { shortDate } from "./format.ts";

export type GoalPeriod = "day" | "week" | "month";
/** What a goal is about. Days off are 1 for Monday to 7 for Sunday, on daily goals only. */
export interface GoalScope { period: GoalPeriod; project: string | null; languages: string[]; days_off: number[]; target_s: number }
export interface Goal extends GoalScope { id: number; done_s: number; off_today: boolean }
export interface GoalList { goals: Goal[]; projects: string[]; languages: string[]; limit: number }
export type GoalResult = "hit" | "miss" | "off";
export interface PastPeriod { from: string; to: string; done_s: number; result: GoalResult }
export interface GoalHistory { goals: (GoalScope & { id: number; periods: PastPeriod[] })[] }

export const DAY_NAMES = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"] as const;
export const MAX_HOURS: Record<GoalPeriod, number> = { day: 24, week: 168, month: 744 };
const HEADS: Record<GoalPeriod, string> = { day: "Today", week: "This week", month: "This month" };

export const scopeText = (goal: { project: string | null; languages: string[] }) =>
  [goal.project ?? "all projects", goal.languages.join(", ")].filter(Boolean).join(" · ");
export const goalName = (goal: GoalScope) => `${HEADS[goal.period]} · ${scopeText(goal)}`;
export const daysOffText = (days: number[]) => (days.length ? `off on ${days.map((d) => DAY_NAMES[d - 1]).join(", ")}` : "");

export const RESULT_WORDS: Record<GoalResult, string> = { hit: "reached", miss: "missed", off: "day off" };

export function periodLabel(period: GoalPeriod, from: string): string {
  if (period === "day") return shortDate(from);
  if (period === "week") return `Week from ${shortDate(from)}`;
  const [y, m] = from.split("-").map(Number);
  return new Date(y, m - 1, 1).toLocaleDateString("en-US", { month: "long", year: "numeric" });
}

/** "5 reached, 2 missed, 1 day off". */
export function historySummary(periods: PastPeriod[]): string {
  const count = (result: GoalResult) => periods.filter((p) => p.result === result).length;
  const off = count("off");
  return [`${count("hit")} reached`, `${count("miss")} missed`, off ? `${off} ${off === 1 ? "day" : "days"} off` : ""].filter(Boolean).join(", ");
}
