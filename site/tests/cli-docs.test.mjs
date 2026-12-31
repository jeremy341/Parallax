import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { fileURLToPath } from "node:url";

const root = new URL("../../", import.meta.url);
const commands = readFileSync(new URL("src/content/docs/docs/commands.md", new URL("../", import.meta.url)), "utf8");
const agents = readFileSync(new URL("src/content/docs/docs/agents.md", new URL("../", import.meta.url)), "utf8");
const cli = readFileSync(fileURLToPath(new URL("tracker/crates/cli/src/main.rs", root)), "utf8");
const report = readFileSync(fileURLToPath(new URL("tracker/crates/cli/src/report.rs", root)), "utf8");
const firstLook = readFileSync(new URL("src/content/docs/docs/first-look.md", new URL("../", import.meta.url)), "utf8");
const sources = readFileSync(fileURLToPath(new URL("tracker/crates/core/src/sources/mod.rs", root)), "utf8");
const opencode = readFileSync(fileURLToPath(new URL("tracker/crates/core/src/sources/opencode.rs", root)), "utf8");
const work = readFileSync(fileURLToPath(new URL("tracker/crates/core/src/sources/work.rs", root)), "utf8");
const cline = readFileSync(fileURLToPath(new URL("tracker/crates/core/src/sources/cline.rs", root)), "utf8");

test("tracking reference documents the required on or off argument", () => {
  assert.ok(cli.includes("parallax tracking on|off"));
  assert.ok(commands.includes("`parallax tracking on\\|off`"));
});

test("report tuning reference states its required historical rule range", () => {
  const line = commands.split("\n").find((entry) => entry.includes("parallax report --json --spans"));
  assert.ok(line);
  assert.ok(report.includes("matches!(o.rule, Rule::V6 | Rule::V7 | Rule::V8 | Rule::V9 | Rule::V11)"));
  assert.ok(line.includes("--rule v1, v3, v4, v5, v6, v7, v8, v9, v10, v11, or parallax_1"));
  assert.ok(line.includes("Tuning requires a `--rule` of v6, v7, v8, v9, or v11."));
});

test("the sample report uses the current CLI total label", () => {
  assert.ok(report.includes('println!("Observed/rule time {}", dur(s.active_secs));'));
  assert.ok(firstLook.includes("Observed/rule time 1h 49m 47s"));
});

test("agent table distinguishes Kilo CLI edit tracing from its extension", () => {
  assert.ok(agents.includes("| Kilo extension | No |"));
  assert.ok(agents.includes("| Kilo CLI | Yes |"));
  assert.ok(sources.includes('opencode::OpenCode::named("kilo_cli", "kilo", opencode::kilo_db())'));
  assert.ok(opencode.includes("work::edit(ts, cwd, sid"));
  assert.ok(work.includes("Kind::AgentEdit {"));
  assert.ok(!cline.includes("Kind::AgentEdit"));
});
