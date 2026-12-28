import { afterEach, describe, expect, test } from "bun:test";
import { createApi } from "@/lib/api";
import { demoSend, resetDemo } from "@/lib/demo";
import { clearDrafts, draftKey, emptyDraft, isEmpty, parseDraft } from "@/lib/desk/draft";
import { mostSecs, parseHours, unionSecs, wholeMinutes } from "@/lib/desk/hours";
import { leaves, verdictSelector } from "@/lib/desk/keys";
import { hours } from "@/lib/format";
import { sameText } from "@/lib/desk/time";
import { appendReply, expandReply } from "@/lib/desk/macros";
import { aloneLine, chosenSecs, decisionForm, missing, NO_SECOND, reviewMode } from "@/lib/desk/rules";
import { listQuery } from "@/lib/queue";
import { submissionHref } from "@/lib/nav";
import { cover } from "@/lib/roles";

const api = createApi(demoSend, { cookie: null, origin: null });
const open = (id: number, program = "harbor-jam") => api.submission(program, id);
const names = (needs: { name: string }[]) => needs.map((n) => n.name);
const H = 3_600_000;
afterEach(() => resetDemo());

describe("hours after stretches are left out", () => {
  test("overlapping cuts count once", () => {
    expect(unionSecs([{ start_ms: 0, end_ms: 2 * H }, { start_ms: H, end_ms: 3 * H }, { start_ms: 4 * H, end_ms: 5 * H }])).toBe(4 * 3600);
  });
  test("never above the claim or the counted time outside the cuts", () => {
    expect(mostSecs(36_000, 39_600, [])).toBe(36_000);
    expect(mostSecs(36_000, 39_600, [{ start_ms: 0, end_ms: 2 * H }])).toBe(32_400);
    expect(mostSecs(3600, 3600, [{ start_ms: 0, end_ms: 9 * H }])).toBe(0);
  });
  test("the hours box", () => {
    expect([parseHours("12h 30m"), parseHours("12:30"), parseHours("12.5"), parseHours("12,5 h"), parseHours("45m")]).toEqual([45_000, 45_000, 45_000, 45_000, 2700]);
    expect([parseHours(""), parseHours("soon"), parseHours("-2"), parseHours("1:75")]).toEqual([null, null, null, null]);
  });
});

describe("what each verdict still needs", () => {
  test("approving everything needs only the required questions", async () => {
    const w = await open(102, "harbor-jam");
    const d = emptyDraft();
    expect(names(missing(w, d, "approved"))).toEqual(["fields"]);
    d.answers = { demo_works: true };
    expect(missing(w, d, "approved")).toEqual([]);
  });
  test("fewer hours need a reason and a message; a cut needs its reason", async () => {
    const w = await open(101);
    const d = { ...emptyDraft(), answers: { demo_works: true } };
    d.cuts = [{ start_ms: w.stretches[0].start_ms, end_ms: w.stretches[0].end_ms, reason: "" }];
    expect(names(missing(w, d, "approved"))).toEqual(["cuts", "reasons", "message"]);
    d.cuts[0].reason = "other_work";
    d.message = "Some of it was other work.";
    expect(missing(w, d, "approved")).toEqual([]);
    expect(names(missing(w, { ...d, hours: "999h" }, "approved"))).toContain("hours");
  });
  test("changes, not accepted and ban", async () => {
    const w = await open(101);
    expect(names(missing(w, emptyDraft(), "changes"))).toEqual(["reasons", "message"]);
    expect(names(missing(w, emptyDraft(), "rejected"))).toEqual(["reasons", "message"]);
    expect(names(missing(w, { ...emptyDraft(), days: "0" }, "ban"))).toEqual(["message", "note", "days"]);
    expect(missing(w, { ...emptyDraft(), message: "m", note: "n", days: "", forever: true }, "ban")).toEqual([]);
  });
  test("only what fits the verdict is sent", async () => {
    const w = await open(101);
    const d = { ...emptyDraft(), message: " hi ", reasons: { fewer: ["other"], changes: ["unfinished"], rejected: [] } };
    expect(decisionForm(w, d, "changes", undefined)).toMatchObject({ reasons: ["unfinished"], cuts: [], message: "hi", version: w.version });
    expect(decisionForm(w, d, "approved", undefined)).toMatchObject({ reasons: [] });
    expect(decisionForm(w, { ...d, forever: true }, "ban", undefined)).toMatchObject({ days: null, reasons: [] });
  });
  test("the demo takes a cut and refuses more than is left", async () => {
    const w = await open(101);
    const d = { ...emptyDraft(), answers: { demo_works: true }, message: "Left out.", cuts: [{ start_ms: w.stretches[0].start_ms, end_ms: w.stretches[1].end_ms, reason: "other_work" }] };
    const form = { csrf: "demo", ...decisionForm(w, d, "approved", undefined) };
    expect(chosenSecs(w, d)).toBeLessThan(w.claimed_secs);
    await expect(api.decide("harbor-jam", 101, { ...form, approved_secs: w.claimed_secs })).rejects.toThrow();
    await api.decide("harbor-jam", 101, form);
    const after = await open(101);
    expect((after.decision ?? after.held)!.cuts).toHaveLength(1);
  });
});

describe("which panel a viewer gets", () => {
  test("by status, claim and role", async () => {
    expect(reviewMode(await open(101))).toBe("start");
    expect(reviewMode(await open(102))).toBe("preview");
    expect(reviewMode(await open(103))).toBe("decide");
    expect(reviewMode(await open(104))).toBe("held");
    expect(reviewMode(await open(120))).toBe("start");
    expect(reviewMode(await open(123))).toBe("ban");
    expect(reviewMode(await open(127))).toBe("closed");
    await api.claim("harbor-jam", 120, { csrf: "demo" });
    expect(reviewMode(await open(120))).toBe("second");
    await api.claim("harbor-jam", 125, { csrf: "demo" });
    expect(reviewMode(await open(125))).toBe("appeal");
  });
  test("a reviewer without the marker gets no second look or ban decision", async () => {
    const w = await open(137, "night-shift");
    expect(w.status).toBe("second_look");
    expect(reviewMode(w)).toBe("closed");
  });
});

describe("the hours sent", () => {
  const odd = async () => ({ ...(await open(101)), claimed_secs: 36_059, counted_secs: 40_000 });
  const approve = (w: Awaited<ReturnType<typeof odd>>, hours: string | null) =>
    ({ form: decisionForm(w, { ...emptyDraft(), hours, answers: { demo_works: true } }, "approved", undefined), needs: names(missing(w, { ...emptyDraft(), hours, answers: { demo_works: true } }, "approved")) });
  test("left alone, the server decides how much is the most", async () => {
    expect(approve(await odd(), null).form).not.toHaveProperty("approved_secs");
  });
  test("typing back what the box shows is never refused, and counts as left alone", async () => {
    const w = await odd();
    const shown = hours(wholeMinutes(w.claimed_secs));
    expect(shown).toBe("10h");
    expect(approve(w, shown)).toMatchObject({ needs: [] });
    expect(approve(w, shown).form).not.toHaveProperty("approved_secs");
  });
  test("fewer hours typed are sent; a decimal is rounded down", async () => {
    expect(approve(await odd(), "9h").form.approved_secs).toBe(32_400);
    expect(parseHours("9.999")).toBe(9 * 3600 + 59 * 60);
    expect(parseHours("0.35")).toBe(21 * 60);
  });
});

describe("check evidence", () => {
  test("a repeated sentence is said once for its neighbours", () => {
    const at = (text: string, day: string) => ({ text, day });
    expect(sameText([at("a", "1"), at("a", "2"), at("b", "3"), at("a", "4")]).map((g) => [g.text, g.items.length])).toEqual([["a", 2], ["b", 1], ["a", 1]]);
  });
});

describe("keys and leaving", () => {
  test("Ctrl+Enter only approves or confirms; with Shift only asks for changes", () => {
    expect(verdictSelector(false)).toBe('[data-verdict="approved"], [data-verdict="confirm"]');
    expect(verdictSelector(true)).toBe('[data-verdict="changes"]');
  });
  test("only a plain click on a link to another page leaves", () => {
    const plain = { button: 0, ctrlKey: false, metaKey: false, shiftKey: false, altKey: false };
    const link = (attrs: Record<string, string>) => ({ getAttribute: (n: string) => attrs[n] ?? null, hasAttribute: (n: string) => n in attrs });
    expect(leaves(plain, link({ href: "/review/jam" }))).toBe(true);
    expect(leaves(plain, link({ href: "https://example.test", target: "_blank" }))).toBe(false);
    expect(leaves(plain, link({ href: "#main" }))).toBe(false);
    expect(leaves({ ...plain, ctrlKey: true }, link({ href: "/review/jam" }))).toBe(false);
    expect(leaves({ ...plain, button: 1 }, link({ href: "/review/jam" }))).toBe(false);
  });
});

describe("when nobody else can answer", () => {
  const member = (username: string, role: "lead" | "reviewer" | "fraud", ...markers: ("final" | "no_review")[]) => ({ username, role, markers });
  test("says who else could confirm a decision or a ban", () => {
    expect(cover([member("me", "lead"), member("r", "reviewer"), member("x", "lead", "no_review")], "me")).toEqual({ confirm: false, ban: false });
    expect(cover([member("me", "lead"), member("f", "fraud", "final")], "me")).toEqual({ confirm: false, ban: false });
    expect(cover([member("me", "lead"), member("f", "reviewer", "final")], "me")).toEqual({ confirm: true, ban: false });
  });
  test("a decision that would be held is final, and the history says so", async () => {
    await api.removeMember("harbor-jam", { csrf: "demo", username: "noor" });
    expect((await api.desk("harbor-jam")).counts.second_look).toBeGreaterThan(0);
    const w = await open(101);
    await api.claim("harbor-jam", 101, { csrf: "demo" });
    const d = { ...emptyDraft(), message: "Copied.", reasons: { fewer: [], changes: [], rejected: ["not_own_work"] } };
    expect(await api.decide("harbor-jam", 101, { csrf: "demo", ...decisionForm(w, d, "rejected", undefined) })).toMatchObject({ status: "rejected" });
    expect(aloneLine(await open(101))).toBe(NO_SECOND);
  });
});

describe("the ban proposal and the lists", () => {
  test("the proposer may take it back", async () => {
    const w = await open(101);
    const d = { ...emptyDraft(), message: "m", note: "n" };
    await api.claim("harbor-jam", 101, { csrf: "demo" });
    await api.decide("harbor-jam", 101, { csrf: "demo", ...decisionForm(w, d, "ban", undefined) });
    const proposed = await open(101);
    expect(proposed.can).toMatchObject({ ban_drop: true, ban_decide: false });
    expect((await api.queue("harbor-jam", { show: "ban_proposed", q: proposed.title })).rows[0].ban).toMatchObject({ note: "n", days: 90 });
    await api.banDrop("harbor-jam", 101, { csrf: "demo", version: proposed.version });
    expect((await open(101)).status).toBe("waiting");
  });
  test("the fraud count is what was asked for", async () => {
    const { counts, rows } = await api.queue("harbor-jam", { show: "fraud", size: 100 });
    expect(counts.fraud).toBe(rows.filter((r) => r.fraud_ask).length);
    expect(rows.length).toBeGreaterThan(counts.fraud!);
  });
  test("links carry the list, and previous and next follow it", async () => {
    const list = listQuery({ show: "waiting", sort: "hours", page: "3", q: "" });
    expect(list).toEqual({ show: "waiting", sort: "hours" } as never);
    expect(submissionHref("jam", 7, "waiting", { sort: "hours", q: "a b" })).toBe("/jam/s/7?sort=hours&q=a+b");
    expect(submissionHref("jam", 7, "done")).toBe("/jam/s/7?show=done");
    const rows = (await api.queue("harbor-jam", { sort: "hours" })).rows;
    expect((await api.submission("harbor-jam", rows[1].id, { sort: "hours" })).around).toMatchObject({ prev: rows[0].id, next: rows[2].id, at: 2 });
  });
});

describe("saved replies and drafts", () => {
  const replies = [{ name: "Nice work", text: "Looks good." }];
  test("/name and a space is replaced", () => {
    expect(expandReply("Hi /nice-work ", 14, replies)).toEqual({ value: "Hi Looks good.", caret: 14 });
    expect(expandReply("x/nice-work ", 12, replies)).toBeNull();
    expect(expandReply("/nope ", 6, replies)).toBeNull();
    expect(expandReply("/nice-work ", 11, replies, 5)).toBeNull();
    expect(appendReply("Hi", replies[0])).toBe("Hi\n\nLooks good.");
  });
  test("one draft per reviewer, program, submission and round", () => {
    expect(new Set([draftKey("u", "a", 1, 1), draftKey("v", "a", 1, 1), draftKey("u", "a", 1, 2), draftKey("u", "a", 2, 1), draftKey("u", "b", 1, 1)]).size).toBe(5);
  });
  test("signing out forgets every draft and nothing else", () => {
    const kept = new Map([["theme", "dark"], [draftKey("u", "a", 1, 1), "{}"], [draftKey("v", "b", 2, 1), "{}"]]);
    clearDrafts({ get length() { return kept.size; }, key: (i) => [...kept.keys()][i] ?? null, removeItem: (key) => void kept.delete(key) });
    expect([...kept.keys()]).toEqual(["theme"]);
  });
  test("a broken stored draft becomes an empty one", () => {
    for (const bad of [null, "nope", "5", '{"message":7,"cuts":[{"start_ms":"x"}]}']) expect(isEmpty(parseDraft(bad))).toBe(true);
    const kept = { ...emptyDraft(), hours: "3h", message: "hello", checks: ["a"] };
    expect(parseDraft(JSON.stringify(kept))).toEqual(kept);
  });
});
