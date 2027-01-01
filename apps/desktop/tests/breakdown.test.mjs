import assert from "node:assert/strict";
import test from "node:test";
import "./resolve-ts.mjs";

const { REST, appLanguages, lanesOf, projectHistory, shortNames, topNamed } = await import("../src/lib/data/breakdown.ts");

const entry = (date, project, editor, language, counted_s) => ({ date, hour: 9, project, editor, language, os: "windows", kind: "editing", counted_s, agent_s: 999 });
const sum = (list) => list.reduce((a, b) => a + b, 0);

test("apps by language: every counted second lands in one cell, with the small names together", () => {
  const entries = [
    entry("2026-01-05", "a", "Zed", "Rust", 500),
    entry("2026-01-05", "a", "Zed", "", 40),
    entry("2026-01-05", "a", "Codex", "Rust", 300),
    entry("2026-01-05", "a", "Vim", "Go", 20),
    entry("2026-01-05", "a", "Emacs", "Lua", 10),
  ];
  const m = appLanguages(entries, 2, 1);
  assert.deepEqual(m.rows.map((r) => [r.id, r.seconds]), [["Zed", 540], ["Codex", 300], [REST, 30]]);
  assert.deepEqual(m.columns.map((c) => [c.id, c.seconds]), [["Rust", 800], ["", 40], [REST, 30]]);
  assert.deepEqual(m.cells, [[500, 40, 0], [300, 0, 0], [0, 0, 30]]);
  assert.equal(m.most, 500);
  assert.equal(sum(m.cells.flat()), sum(entries.map((e) => e.counted_s)));
  assert.equal(topNamed([{ name: "", counted_s: 9 }, { name: "Rust", counted_s: 5 }]).name, "Rust");
  assert.equal(topNamed([{ name: "", counted_s: 9 }]), undefined);
});

test("lanes: one per project and date, largest first, the others summed", () => {
  const dates = ["2026-01-04", "2026-01-05", "2026-01-06"];
  const entries = [
    entry("2026-01-04", "small", "Zed", "", 10),
    entry("2026-01-05", "big", "Zed", "", 100),
    entry("2026-01-06", "big", "Zed", "", 50),
    entry("2026-01-06", "mid", "Zed", "", 60),
    entry("2026-01-06", "tiny", "Zed", "", 1),
    entry("2025-12-31", "old", "Zed", "", 900),
  ];
  const all = lanesOf(entries, dates, false, 2);
  assert.deepEqual(all.lanes.map((l) => [l.name, l.values, l.total]), [["big", [0, 100, 50], 150], ["mid", [0, 0, 60], 60]]);
  assert.deepEqual(all.rest, { projects: 2, seconds: 11 });
  assert.equal(all.most, 100);
  // A single project past the limit is shown rather than called "1 more".
  assert.equal(lanesOf(entries, dates, false, 3).lanes.length, 4);
});

test("lanes by week start on Monday and say how many days each week has", () => {
  // 2026-01-04 is a Sunday.
  const weeks = lanesOf([entry("2026-01-04", "a", "", "", 10), entry("2026-01-06", "a", "", "", 20)], ["2026-01-04", "2026-01-05", "2026-01-06"], true, 5);
  assert.deepEqual(weeks.columns, [{ date: "2026-01-04", days: 1 }, { date: "2026-01-05", days: 2 }]);
  assert.deepEqual(weeks.lanes[0].values, [10, 20]);
  assert.deepEqual(lanesOf([], [], false, 5), { columns: [], lanes: [], rest: { projects: 0, seconds: 0 }, most: 0 });
});

test("a project's history is only used where it adds up to the figure shown", () => {
  const history = [
    entry("2026-01-05", "game", "Zed", "Rust", 3000),
    entry("2025-11-01", "game", "Zed", "Rust", 700),
    entry("2026-01-05", "other", "Zed", "Rust", 50),
  ];
  const own = projectHistory(history, "game", ["2026-01-05"], 3030);
  assert.equal(own.all.length, 2);
  assert.equal(own.recent.length, 1);
  assert.equal(projectHistory(history, "game", ["2026-01-05"], 5000), undefined);
  assert.equal(projectHistory(history, "none", ["2026-01-05"], 0), undefined);
  // Quiet on these dates, as the page says, but with older history to draw.
  assert.equal(projectHistory(history, "game", ["2026-02-01"], 0).all.length, 2);
});

test("short names drop the owner unless two repositories share a name", () => {
  assert.deepEqual(shortNames(["me/game", "you/site", "me/site", "notes"]), ["game", "you/site", "me/site", "notes"]);
});
