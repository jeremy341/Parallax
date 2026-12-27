import { afterEach, describe, expect, test } from "bun:test";
import { createApi } from "@/lib/api";
import { demoSend, resetDemo } from "@/lib/demo";
import { draftKey, emptyDraft, isEmpty, parseDraft } from "@/lib/desk/draft";
import { mostSecs, parseHours, unionSecs } from "@/lib/desk/hours";
import { appendReply, expandReply } from "@/lib/desk/macros";
import { normalize } from "@/lib/desk/normalize";
import { decisionForm, missing, reviewMode } from "@/lib/desk/rules";

const api = createApi(demoSend, { cookie: null, origin: null });
const open = async (id: number, program = "harbor-jam") => normalize(await api.submission(program, id));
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
    expect(decisionForm(w, d, "approved", undefined)).toMatchObject({ reasons: [], approved_secs: w.claimed_secs });
    expect(decisionForm(w, { ...d, forever: true }, "ban", undefined)).toMatchObject({ days: null, reasons: [] });
  });
  test("the demo takes a cut and refuses more than is left", async () => {
    const w = await open(101);
    const d = { ...emptyDraft(), answers: { demo_works: true }, message: "Left out.", cuts: [{ start_ms: w.stretches[0].start_ms, end_ms: w.stretches[1].end_ms, reason: "other_work" }] };
    const form = { csrf: "demo", ...decisionForm(w, d, "approved", undefined) };
    expect(form.approved_secs).toBeLessThan(w.claimed_secs);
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
  test("an old server's answer does not crash", async () => {
    const w = await open(101);
    const bare = normalize({ ...w, fields: undefined, my_replies: undefined, fraud: undefined, hold: undefined, around: undefined, can: { claim: false, decide: true, second: false, reopen: false } } as never);
    expect(bare.fields).toEqual([]);
    expect(bare.can.ban_propose).toBe(false);
    expect(reviewMode(bare)).toBe("decide");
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
  test("one draft per program, submission and round", () => {
    expect(new Set([draftKey("a", 1, 1), draftKey("a", 1, 2), draftKey("a", 2, 1), draftKey("b", 1, 1)]).size).toBe(4);
  });
  test("a broken stored draft becomes an empty one", () => {
    for (const bad of [null, "nope", "5", '{"message":7,"cuts":[{"start_ms":"x"}]}']) expect(isEmpty(parseDraft(bad))).toBe(true);
    const kept = { ...emptyDraft(), hours: "3h", message: "hello", checks: ["a"] };
    expect(parseDraft(JSON.stringify(kept))).toEqual(kept);
  });
});
