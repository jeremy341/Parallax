// Every page of the desk, who gets the link, and where it sits. The sidebar, the tab row and the search read this one list.
import { queueHref } from "./queue";
import type { Counts, ListQuery, Show, You } from "./types";

export type NavGroupId = "review" | "records" | "program";

export interface NavItem {
  id: string;
  /** Below /review/{program}. "" is the program's first page. */
  path: string;
  label: string;
  glyph: string;
  group: NavGroupId;
  /** In the tab row over the queues, or under its "More". */
  tab?: "tab" | "more";
  count?: keyof Counts;
  /** The queue list the page shows. */
  show?: Show;
  may: (you: You) => boolean;
}

const team = (you: You) => you.role !== "fraud";
const lead = (you: You) => you.can.lead;

export const NAV: NavItem[] = [
  { id: "queue", path: "", label: "Needs review", glyph: "list", group: "review", tab: "tab", count: "waiting", show: "waiting", may: team },
  { id: "reviewed", path: "reviewed", label: "Reviewed", glyph: "checkmark", group: "review", tab: "tab", show: "done", may: team },
  { id: "fraud-reviews", path: "fraud-reviews", label: "Fraud reviews", glyph: "view", group: "review", tab: "tab", count: "fraud", show: "fraud", may: (you) => you.can.fraud },
  { id: "proposed-bans", path: "proposed-bans", label: "Proposed bans", glyph: "important", group: "review", tab: "tab", count: "ban_proposed", show: "ban_proposed", may: lead },
  { id: "spot-check", path: "spot-check", label: "Spot check", glyph: "explore", group: "review", tab: "tab", count: "second_look", show: "second_look", may: (you) => you.can.final },
  { id: "appeals", path: "appeals", label: "Appeals", glyph: "reply", group: "review", tab: "tab", count: "appeal", show: "appeal", may: team },
  { id: "stats", path: "stats", label: "Stats", glyph: "analytics", group: "records", tab: "more", may: team },
  { id: "log", path: "log", label: "Reviewer log", glyph: "history", group: "records", tab: "more", may: team },
  { id: "audit", path: "audit", label: "Audit", glyph: "clock", group: "records", tab: "more", may: lead },
  { id: "guidelines", path: "guidelines", label: "Guidelines", glyph: "docs", group: "records", tab: "more", may: team },
  { id: "team", path: "team", label: "Team", glyph: "friend", group: "program", may: team },
  { id: "settings", path: "settings", label: "Settings", glyph: "settings", group: "program", may: lead },
  { id: "fields", path: "fields", label: "Review fields", glyph: "edit", group: "program", may: lead },
  { id: "replies", path: "replies", label: "Saved replies", glyph: "message", group: "program", may: team },
  { id: "bans", path: "bans", label: "Bans", glyph: "private", group: "program", may: lead },
  { id: "developers", path: "developers", label: "Developers", glyph: "code", group: "program", may: lead },
];

export const GROUPS: { id: NavGroupId; label: string; glyph: string }[] = [
  { id: "review", label: "Review", glyph: "checkmark" },
  { id: "records", label: "Records", glyph: "history" },
  { id: "program", label: "Program", glyph: "controls" },
];

export const navFor = (you: You) => NAV.filter((item) => item.may(you));
/** The pages refuse what the links leave out. */
export const mayOpen = (you: You, id: string) => NAV.some((item) => item.id === id && item.may(you));

/** Paths for next/link, which adds /review itself. */
export const programHref = (slug: string, path = "") => `/${encodeURIComponent(slug)}${path ? `/${path}` : ""}`;
/** One submission's desk, reached from a list: previous and next then walk that list. */
export const submissionHref = (slug: string, id: number, show?: Show, narrow: ListQuery = {}) =>
  queueHref(programHref(slug, `s/${id}`), { ...narrow, show: show === "waiting" ? undefined : show });

/** The item whose page holds this address. A submission belongs to "Needs review". */
export function activeItem(pathname: string, slug: string, items: NavItem[] = NAV): NavItem | undefined {
  const [, program, page = ""] = pathname.split("/");
  if (decodeURIComponent(program ?? "") !== slug) return undefined;
  return items.find((item) => item.path === (page === "s" ? "" : page));
}

/** A single submission is open: the sidebar gives its width to the desk. */
export const isDeskPath = (pathname: string) => /^\/[^/]+\/s\/\d+/.test(pathname);
