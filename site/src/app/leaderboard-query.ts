// What the leaderboard address asks for. Language boards are for the week or the month only.
export const PERIODS = [["today", "Today"], ["week", "Last 7 days"], ["month", "This month"]] as const;
export type Period = (typeof PERIODS)[number][0];
export interface LeaderboardAsk { period: Period; language: string; find: string }

export function leaderboardFrom(params: URLSearchParams): LeaderboardAsk {
  const value = params.get("period");
  const period = value === "week" || value === "month" ? value : "today";
  return { period, language: period === "today" ? "" : params.get("language") ?? "", find: (params.get("find") ?? "").trim() };
}

/** The query of /api/app/leaderboard. */
export function leaderboardQuery({ period, language, find }: LeaderboardAsk): string {
  const params = new URLSearchParams({ period });
  if (language && period !== "today") params.set("language", language);
  if (find) params.set("find", find);
  return String(params);
}
