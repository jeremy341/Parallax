import { describe, expect, test } from "bun:test";
import { opensRow } from "@/components/queue/QueueTable";
import { stepIndex } from "@/components/shell/rail-keys";
import { pageWindow } from "@/lib/paging";
import { pollWhileVisible } from "@/lib/pollWhileVisible";
import { parseQueueQuery, queueHref } from "@/lib/queue";

describe("the queue's address", () => {
  test("keeps only what it may say", () => {
    expect(parseQueueQuery({ page: "-1", size: "999", sort: "best", flag: "x", from: "today", q: "  " })).toEqual({
      q: undefined, sort: undefined, flag: undefined, from: undefined, to: undefined, page: 1, size: 15,
    });
    expect(parseQueueQuery({ page: "3", size: "50", sort: "hours", flag: "held", from: "2026-12-01", q: " frog " })).toMatchObject({
      page: 3, size: 50, sort: "hours", flag: "held", from: "2026-12-01", q: "frog",
    });
  });

  test("links leave out the usual values", () => {
    expect(queueHref("/jam", { page: 1, size: 15, q: "" })).toBe("/jam");
    expect(queueHref("/jam", { page: 2, size: 20, q: "a b" })).toBe("/jam?page=2&size=20&q=a+b");
  });
});

test("pagers keep the ends and mark gaps", () => {
  expect(pageWindow(1, 1)).toEqual([1]);
  expect(pageWindow(1, 10)).toEqual([1, 2, 3, "gap", 10]);
  expect(pageWindow(5, 10)).toEqual([1, 2, 3, 4, 5, 6, 7, "gap", 10]);
  expect(pageWindow(99, 4)).toEqual([1, 2, 3, 4]);
});

test("a row click leaves links and new-tab clicks to the browser", () => {
  const plain = { defaultPrevented: false, button: 0, ctrlKey: false, metaKey: false, shiftKey: false, altKey: false, target: {} };
  expect(opensRow(plain)).toBe(true);
  expect(opensRow({ ...plain, ctrlKey: true })).toBe(false);
  expect(opensRow({ ...plain, button: 1 })).toBe(false);
  expect(opensRow({ ...plain, target: { closest: () => ({}) } })).toBe(false);
});

test("sidebar keys stop at the ends", () => {
  expect([stepIndex("ArrowDown", 4, 5), stepIndex("ArrowUp", 0, 5), stepIndex("Home", 3, 5), stepIndex("End", 0, 5)]).toEqual([4, 0, 0, 4]);
});

test("a hidden tab asks nothing, and reads at once on return", () => {
  let listener = () => {};
  const page = { visibilityState: "hidden" as DocumentVisibilityState, addEventListener: (_: string, l: any) => void (listener = l), removeEventListener: () => {} };
  let reads = 0;
  const stop = pollWhileVisible(() => reads++, 10_000, page);
  listener();
  expect(reads).toBe(0);
  page.visibilityState = "visible";
  listener();
  expect(reads).toBe(1);
  stop();
});
