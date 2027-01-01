// The shapes of /api/app/boards and the order of a board's members.

export interface BoardList {
  boards: { id: number; name: string; owner: boolean; owner_username: string; members: number }[];
  max_made: number;
  max_joined: number;
  max_members: number;
}
export interface BoardMember {
  username: string;
  display_name: string | null;
  me: boolean;
  owner: boolean;
  today_s: number;
  week_s: number;
  month_s: number;
  streak_days: number;
}
export interface Board { id: number; name: string; owner: boolean; code: string | null; max_members: number; members: BoardMember[] }
export interface Invite {
  name: string;
  owner: { username: string; display_name: string | null };
  members: number;
  max_members: number;
  full: boolean;
  joined: boolean;
  id: number | null;
}

export const BOARD_PERIODS = [["today", "Today"], ["week", "Last 7 days"], ["month", "This month"]] as const;
export type BoardPeriod = (typeof BOARD_PERIODS)[number][0];

export const periodFrom = (value: string | null): BoardPeriod => (value === "today" || value === "month" ? value : "week");

/** Most time first for the period. Equal times share a rank and go by username. */
export function ranked(members: readonly BoardMember[], period: BoardPeriod) {
  const key = `${period}_s` as const;
  const sorted = [...members].sort((a, b) => b[key] - a[key] || a.username.localeCompare(b.username));
  let rank = 0;
  return sorted.map((member, i) => {
    if (i === 0 || member[key] !== sorted[i - 1][key]) rank = i + 1;
    return { member, rank, seconds: member[key] };
  });
}
