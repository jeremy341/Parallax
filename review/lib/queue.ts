// The queue's address bar: what it may say, and links that keep it. Adapted from loadout's queue-view; see NOTICE.md.
import type { Flag, ListQuery, QueueQuery, Show, Sort } from "./types";

export type Search = Record<string, string | string[] | undefined>;

export const PAGE_SIZES = [15, 20, 50, 100];
const SORTS: Sort[] = ["oldest", "newest", "hours"];
const FLAGS: Flag[] = ["notice", "fraud", "held"];
const DAY = /^\d{4}-\d{2}-\d{2}$/;

const one = (value: Search[string]) => (typeof value === "string" ? value.trim() : "");

export function parseQueueQuery(search: Search): Omit<QueueQuery, "show"> {
  const page = Number(one(search.page));
  const size = Number(one(search.size));
  const day = (value: Search[string]) => (DAY.test(one(value)) ? one(value) : undefined);
  return {
    q: one(search.q).slice(0, 100) || undefined,
    sort: SORTS.find((s) => s === one(search.sort)),
    flag: FLAGS.find((f) => f === one(search.flag)),
    from: day(search.from),
    to: day(search.to),
    page: Number.isSafeInteger(page) && page > 1 ? page : 1,
    size: PAGE_SIZES.includes(size) ? size : 15,
  };
}

export function queueHref(path: string, query: object): string {
  const params = new URLSearchParams();
  for (const [key, value] of Object.entries(query)) {
    const usual = (key === "page" && value === 1) || (key === "size" && value === 15);
    if (value !== undefined && value !== "" && !usual) params.set(key, String(value));
  }
  return params.size ? `${path}?${params}` : path;
}

const SHOWS: Show[] = ["waiting", "second_look", "appeal", "mine", "done", "ban_proposed", "fraud"];

/** The list an address names, with what narrows it. Links to a submission carry this. */
export function listQuery(search: Search): ListQuery {
  const { page: _page, size: _size, ...narrow } = parseQueueQuery(search);
  return { show: SHOWS.find((s) => s === search.show), ...narrow };
}
