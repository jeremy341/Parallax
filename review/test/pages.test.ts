// The rules behind the record and program pages.
import { afterEach, describe, expect, test } from "bun:test";
import { Glob } from "bun";
import { createApi, type ApiError } from "@/lib/api";
import { demoSend, resetDemo } from "@/lib/demo";
import { alsoMay, ownList } from "@/lib/desk/rules";
import { repliesProblem } from "@/lib/desk/macros";
import { addressProblem, formProblem } from "@/lib/developers";
import { blankField, cleanFields, fieldsProblem, move, MOST_FIELDS } from "@/lib/fields";
import { who } from "@/lib/format";
import { mayOpen, NAV } from "@/lib/nav";
import { chartBars, scaleTop } from "@/lib/stats";
import type { Field, Marker, Role, Workspace, You } from "@/lib/types";

function you(role: Role, markers: Marker[] = []): You {
  const lead = role === "lead";
  const review = role !== "fraud" && !markers.includes("no_review");
  const final = review && (lead || markers.includes("final"));
  return { username: "a", name: null, role, markers, can: { review, final, fraud: lead || role === "fraud" || markers.includes("final"), lead } };
}
const opens = (user: You) => NAV.map((i) => i.id).filter((id) => mayOpen(user, id));

afterEach(resetDemo);

describe("who may open which page", () => {
  const leadOnly = ["audit", "settings", "fields", "bans", "developers", "proposed-bans"];
  test("a lead opens all of them", () => expect(opens(you("lead"))).toHaveLength(NAV.length));
  test("a reviewer opens no lead page", () => {
    for (const id of leadOnly) expect(mayOpen(you("reviewer"), id)).toBe(false);
    for (const id of ["team", "replies", "log", "stats", "guidelines"]) expect(mayOpen(you("reviewer"), id)).toBe(true);
    for (const id of ["spot-check", "fraud-reviews"]) {
      expect(mayOpen(you("reviewer"), id)).toBe(false);
      expect(mayOpen(you("reviewer", ["final"]), id)).toBe(true);
    }
  });
  test("a fraud reviewer opens fraud reviews and nothing else", () => expect(opens(you("fraud"))).toEqual(["fraud-reviews"]));
  test("an unknown page is nobody's", () => expect(mayOpen(you("lead"), "pay")).toBe(false));
  test("every page in the list exists", async () => {
    const found = new Set<string>();
    for await (const file of new Glob("**/page.tsx").scan("app/[program]")) found.add(file.replaceAll("\\", "/").replace("(tabs)/", "").replace(/\/?page\.tsx$/, ""));
    for (const item of NAV) expect(found).toContain(item.path);
  });
});

describe("the submit link's form", () => {
  test("names stand only after the ?", () => {
    expect(formProblem("")).toBeNull();
    expect(formProblem("https://forms.example.com/f?h={hours}&r={review_url}")).toBeNull();
    expect(formProblem("http://localhost:3000/f?h={hours}")).toBeNull();
    for (const bad of ["http://forms.example.com/f", "https://forms.example.com/{hours}", "https://forms.example.com/f?a={email}", "https://forms.example.com/f?a={hours", "https://forms.example.com/f#x", "nonsense"]) {
      expect(formProblem(bad)).not.toBeNull();
    }
  });
  test("the demo saves and turns it off", async () => {
    const api = createApi(demoSend, { cookie: null, origin: null });
    await api.saveSubmitForm("harbor-jam", { csrf: "demo", url: "" });
    expect((await api.developers("harbor-jam")).form_url).toBe("");
  });
});

describe("the review field editor", () => {
  const field = (change: Partial<Field>): Field => ({ ...blankField(), label: "Works", ...change });
  test("labels are needed and differ", () => {
    expect(fieldsProblem([field({ label: " " })])).toContain("needs a label");
    expect(fieldsProblem([field({}), field({ label: "works" })])).toContain("Two questions");
    expect(fieldsProblem([field({})])).toBeNull();
  });
  test("a choice needs two different options", () => {
    expect(fieldsProblem([field({ kind: "select", options: ["One", " "] })])).toContain("two options");
    expect(fieldsProblem([field({ kind: "select", options: ["One", "One"] })])).toContain("twice");
    expect(fieldsProblem([field({ kind: "select", options: ["One", "Two"] })])).toBeNull();
  });
  test("at most twenty options of a hundred characters", () => {
    expect(fieldsProblem([field({ kind: "select", options: Array.from({ length: 21 }, (_, i) => `o${i}`) })])).toContain("more than 20");
    expect(fieldsProblem([field({ kind: "select", options: ["a", "b".repeat(101)] })])).toContain("longer than 100");
  });
  test("at most twenty, archived ones are not counted or sent", () => {
    const many = Array.from({ length: MOST_FIELDS + 1 }, (_, i) => field({ label: `Q${i}` }));
    expect(fieldsProblem(many)).toContain("At most 20");
    expect(fieldsProblem([...many.slice(1), field({ label: "old", archived: true })])).toBeNull();
  });
  test("only a choice keeps options", () => expect(cleanFields([field({ kind: "text", options: ["x"] })])[0].options).toEqual([]));
  test("moving stops at the ends", () => {
    expect(move([1, 2, 3], 0, -1)).toEqual([1, 2, 3]);
    expect(move([1, 2, 3], 2, -1)).toEqual([1, 3, 2]);
  });
  test("the demo keeps order and archives what is left out", async () => {
    const api = createApi(demoSend, { cookie: null, origin: null });
    const [first, second] = (await api.settings("harbor-jam")).fields!;
    await api.saveFields("harbor-jam", { csrf: "demo", fields: [second, { ...blankField(), label: "New" }] });
    const after = (await api.settings("harbor-jam")).fields!;
    expect(after.map((f) => [f.label, f.archived])).toEqual([[second.label, false], ["New", false], [first.label, true]]);
    expect(after[1].id).not.toBe("");
  });
});

describe("stats", () => {
  const now = Date.parse("2026-03-31T12:00:00Z");
  const day = (d: string, approved: number, changes = 0, rejected = 0) => ({ day: d, approved, changes, rejected });
  test("one bar a day with empty days kept", () => {
    const bars = chartBars([day("2026-03-31", 2, 1), day("2026-03-25", 1), day("2026-01-01", 9)], 7, now);
    expect(bars.map((b) => b.to)).toEqual(["2026-03-25", "2026-03-26", "2026-03-27", "2026-03-28", "2026-03-29", "2026-03-30", "2026-03-31"]);
    expect([bars[0].approved, bars[1].approved, bars[6].approved, bars[6].changes]).toEqual([1, 0, 2, 1]);
  });
  test("a long span is drawn a week a bar, and nothing is lost", () => {
    const bars = chartBars([day("2026-01-01", 3), day("2026-03-31", 2)], 0, now);
    expect(bars[0].from).toBe("2026-01-01");
    expect(bars.length).toBe(13);
    expect(bars.reduce((n, b) => n + b.approved, 0)).toBe(5);
  });
  test("all time with no decisions is today alone", () => expect(chartBars([], 0, now)).toHaveLength(1));
  test("the scale is a round number at or above the tallest bar", () => {
    const top = (n: number) => scaleTop(chartBars([day("2026-03-31", n)], 7, now));
    expect([top(0), top(3), top(7), top(17), top(23), top(150)]).toEqual([4, 4, 8, 20, 40, 200]);
  });
});

describe("secrets are shown once", () => {
  const api = createApi(demoSend, { cookie: null, origin: null });
  test("reading a page again never gives a key, secret or invite link back", async () => {
    const { key } = await api.newKey("harbor-jam", { csrf: "demo", name: "x" });
    const { client_secret } = await api.newSecret("harbor-jam", { csrf: "demo" });
    const { secret } = await api.newWebhook("harbor-jam", { csrf: "demo", url: "https://example.test/h" });
    const { url } = await api.invite("harbor-jam", { csrf: "demo", role: "reviewer" });
    const seen = JSON.stringify([await api.developers("harbor-jam"), await api.team("harbor-jam"), await api.audit("harbor-jam")]);
    for (const once of [key, client_secret, secret, url.split("/").at(-1)!]) expect(seen).not.toContain(once);
  });
  test("no page that shows one moves to another address or stores it", async () => {
    for await (const file of new Glob("components/{Copy,program/**/*}.tsx").scan(".")) {
      const text = await Bun.file(file).text();
      expect({ file, found: text.match(/router\.(push|replace)|localStorage|sessionStorage|writeStored|history\.|location\.(href|assign|search|hash)/)?.[0] }).toEqual({ file, found: undefined });
    }
  });
});

describe("the small rules", () => {
  const w = (change: object) => ({ username: "bo", connected: true, status: "waiting", appeal: null, ...change }) as unknown as Workspace;
  test("notes and pictures are for anyone but the maker, recheck for reviewers", () => {
    expect(alsoMay(w({}), you("fraud"))).toEqual({ note: true, pictures: true, recheck: false });
    expect(alsoMay(w({}), you("reviewer"))).toEqual({ note: true, pictures: true, recheck: true });
    expect(alsoMay(w({ username: "a" }), you("lead"))).toEqual({ note: false, pictures: false, recheck: false });
    expect(alsoMay(w({ status: "approved" }), you("lead")).recheck).toBe(false);
  });
  test("previous and next follow the submission's own list", () => {
    expect(ownList(w({ status: "approved" }), you("reviewer"))).toBe("done");
    expect(ownList(w({ status: "approved", appeal: {} }), you("reviewer"))).toBe("appeal");
    expect(ownList(w({ status: "second_look" }), you("reviewer"))).toBe("waiting");
    expect(ownList(w({ status: "second_look" }), you("lead"))).toBe("second_look");
    expect(ownList(w({}), you("fraud"))).toBe("fraud");
  });
  test("a name is the display name, else @username", () => {
    expect(who("kim", { kim: "Kim Berg" })).toBe("Kim Berg");
    expect(who("kim", {})).toBe("@kim");
    expect(who("server")).toBe("Parallax");
  });
  test("replies need names that type differently", () => {
    expect(repliesProblem([{ name: "Nice work", text: "a" }, { name: "nice-work", text: "b" }])).toContain("/nice-work");
    expect(repliesProblem([{ name: "a", text: "" }])).toContain("needs its text");
  });
  test("return addresses", () => {
    expect(addressProblem("https://a.example/cb")).toBeNull();
    expect(addressProblem("http://localhost:3000/cb")).toBeNull();
    expect(addressProblem("http://a.example/cb")).toContain("https");
    expect(addressProblem("https://a.example/cb?x=1")).toContain("?");
  });
});

test("the guidelines are read by version", async () => {
  const api = createApi(demoSend, { cookie: null, origin: null });
  await api.saveGuidelines("harbor-jam", { csrf: "demo", text: "new", read_again: true });
  expect((await api.desk("harbor-jam")).guidelines).toEqual({ version: 2, read: 1 });
  await expect(api.readGuidelines("harbor-jam", { csrf: "demo", version: 1 })).rejects.toMatchObject({ code: "changed" } satisfies Partial<ApiError>);
  await api.readGuidelines("harbor-jam", { csrf: "demo", version: 2 });
  expect((await api.guidelines("harbor-jam")).read).toBe(2);
});

test("a fraud reviewer can save a score", async () => {
  const api = createApi(demoSend, { cookie: null, origin: null });
  await api.setRole("harbor-jam", { csrf: "demo", username: "noor", role: "lead" });
  await api.setRole("harbor-jam", { csrf: "demo", username: "sam", role: "fraud" });
  const [row] = (await api.queue("harbor-jam", { show: "fraud" })).rows;
  await api.fraud("harbor-jam", row.id, { csrf: "demo", score: 35, note: "Looks natural." });
  expect((await api.submission("harbor-jam", row.id)).fraud!.scores.at(-1)!.score).toBe(35);
});
