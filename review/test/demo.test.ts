import { afterEach, describe, expect, test } from "bun:test";
import { Glob } from "bun";
import { chosenSend, createApi, httpSend, type ApiError } from "@/lib/api";
import { demoSend, resetDemo } from "@/lib/demo";

const code = (promise: Promise<unknown>) => promise.then(() => null, (e: ApiError) => e.code ?? e.status);

afterEach(() => {
  delete process.env.REVIEW_DEMO;
  resetDemo();
});

describe("demo mode stays behind its switch", () => {
  test("without REVIEW_DEMO=1 everything goes to the server", async () => {
    for (const value of [undefined, "0", "true"]) {
      if (value === undefined) delete process.env.REVIEW_DEMO;
      else process.env.REVIEW_DEMO = value;
      expect(await chosenSend()).toBe(httpSend);
    }
    process.env.REVIEW_DEMO = "1";
    expect(await chosenSend()).toBe(demoSend);
  });

  test("only lib/api.ts imports the made-up data", async () => {
    const found: string[] = [];
    for await (const file of new Glob("{app,components,lib}/**/*.{ts,tsx}").scan(".")) {
      const path = file.replaceAll("\\", "/");
      if (path.startsWith("lib/demo/")) continue;
      if (/(from\s+|import\()["'](\.\/demo|\.\.\/demo|@\/lib\/demo)(\/[^"']*)?["']/.test(await Bun.file(file).text())) found.push(path);
    }
    expect(found).toEqual(["lib/api.ts"]);
  });
});

describe("the demo keeps the rules", () => {
  const api = createApi(demoSend, { cookie: null, origin: null });
  const csrf = "demo";
  const form = { csrf, outcome: "approved" as const, cuts: [], reasons: [], checks: [], message: "", note: "", answers: { demo_works: true } };

  test("about forty submissions in every state", async () => {
    const all = [];
    for (const show of ["waiting", "second_look", "ban_proposed", "done"] as const) all.push(...(await api.queue("harbor-jam", { show, size: 100 })).rows);
    expect(all.length).toBeGreaterThanOrEqual(30);
    expect(new Set(all.map((row) => row.status)).size).toBe(7);
  });

  test("review next claims, and deciding moves it on", async () => {
    const { id } = await api.next("harbor-jam", { csrf });
    const open = await api.submission("harbor-jam", id!);
    expect(open.claim?.mine).toBe(true);
    await api.decide("harbor-jam", id!, { ...form, version: open.version });
    expect((await api.queue("harbor-jam", { show: "waiting", size: 100 })).rows.map((r) => r.id)).not.toContain(id);
  });

  test("held, stale and forged writes are refused", async () => {
    const [row] = (await api.queue("harbor-jam")).rows;
    expect(await code(api.decide("harbor-jam", row.id, { ...form, version: 99 }))).toBe("changed");
    await api.hold("harbor-jam", row.id, { csrf, reason: "wait" });
    expect(await code(api.decide("harbor-jam", row.id, { ...form, version: 2 }))).toBe("held");
    expect(await code(api.note("harbor-jam", row.id, { csrf: "no", body: "x" }))).toBe(403);
  });

  test("a reviewer cannot open lead things, and another program's id is not found", async () => {
    expect(await code(api.audit("night-shift"))).toBe(403);
    expect(await code(api.queue("night-shift", { show: "second_look" }))).toBe(403);
    expect(await code(api.submission("night-shift", 101))).toBe(404);
  });
});
