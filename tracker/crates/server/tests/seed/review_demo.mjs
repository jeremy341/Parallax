// Made-up accounts, programs and records for trying program review on a local server. See docs/review.md,
// "Try it locally". It sends no submissions: review_send.mjs does that through the programs' API.
// Prints SQL and writes the proof pictures: node review_demo.mjs <PARALLAX_PROOF_DIR> | psql <empty migrated database>
// Once review_send.mjs has sent the submissions, this holds one, asks for one fraud review and proposes one ban:
// node review_demo.mjs --marks | psql <the same database>
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { crc32, deflateSync } from "node:zlib";

const proofDir = process.argv[2];
if (!proofDir) throw new Error("give the server's PARALLAX_PROOF_DIR, or --marks");

if (proofDir === "--marks") {
  const id = (name) => `(SELECT s.id FROM submissions s JOIN programs p ON p.id = s.program_id WHERE p.slug = 'games' AND s.external_id = 'demo-${name}')`;
  const by = (name) => `(SELECT id FROM users WHERE username = '${name}')`;
  const event = (who, actor, text, detail) => `INSERT INTO submission_events (submission_id, actor_id, by_role, text, detail)
VALUES (${id(who)}, ${by(actor)}, 'reviewer', '${text}', '${detail}');`;
  console.log(`BEGIN;
UPDATE submissions SET held_by = ${by("kim")}, held_at = now(), held_reason = 'Asked the participant about the repository.',
    version = version + 1 WHERE id = ${id("cy")};
${event("cy", "kim", "Put on hold", "Asked the participant about the repository.")}
INSERT INTO submission_fraud (submission_id, round, kind, note, by_id)
SELECT id, round, 'ask', 'Same stretches as another account. Please look.', ${by("rev")} FROM submissions WHERE id = ${id("dee")};
${event("dee", "rev", "Asked for a fraud review", "Same stretches as another account. Please look.")}
INSERT INTO submission_decisions (submission_id, round, kind, state, outcome, reasons, cuts, checks, based_on, message, note, decided_by, ban_days)
SELECT id, round, 'decision', 'held', 'ban', ARRAY['banned'], '[]', '[]', jsonb_build_object('stretches', stretches, 'checks', checks, 'clear', clear),
    'Most of this time looks automated.', 'Input on an exact beat for 90 minutes.', ${by("rev")}, 30 FROM submissions WHERE id = ${id("bo")};
UPDATE submissions SET status = 'ban_proposed', version = version + 1 WHERE id = ${id("bo")};
${event("bo", "rev", "Proposed a ban", "Input on an exact beat for 90 minutes.")}
COMMIT;`);
  process.exit();
}

const DAY = 86400, today = Math.floor(Date.now() / 1000 / DAY) * DAY;
const at = (daysAgo, hour) => today - daysAgo * DAY + hour * 3600;
let seed = 7;
const random = (n) => (seed = (seed * 48271) % 2147483647) % n;
const q = (value) => `'${String(value).replaceAll("'", "''")}'`;
const out = [];
const insert = (table, columns, rows) => {
  for (let i = 0; i < rows.length; i += 500) out.push(`INSERT INTO ${table} (${columns}) VALUES\n${rows.slice(i, i + 500).map((r) => `(${r})`).join(",\n")};`);
};

// Sign in on the mock page with the name and `<name>@demo.test`. These are the subjects it then has.
const users = [
  ["boss", "admin", "7629bcd57a4a504f97d34f47922780d6d879091c43db1f2a21f0d98a106a72f7"],
  ["rev", "user", "b0fdd9ac5d856171018bdae69cfeafe15957231a8bbe63b6a1cdb6980553971e"],
  ["kim", "user", "a89ac26846794d1487d9b5c61ea609c63b61205a1af1532bcccf9bdc00024247"],
  ["lou", "user", "48774f178c0afeffb928eb90ba75f24c62a177da9d6394fcae6a9ff052dec8f5"],
  ["fay", "user", "a0715d018278d2777956e1e1801228040bf49748d7fa41ec3859e69115fde8c4"],
  ["pat", "user", "fa45bf5b54a4fcf903b3a80a33e11d33e34d9509b0cc3f3336202dc9e265f866"],
  ["ada", "user", "46e9779b80a33e6da7e77cfc112c962c24cfd6ab35a420ed6448044b2ae08593"],
  ["bo", "user", "984e311f6b262d444e5d9104b7583453efbde0dc0022dd1129d022294bdda913"],
  ["cy", "user", "16fe582da34f8213db67e4316109c69f7efb25f11bda2e35f6fb6137467fdbf2"],
  ["dee", "user", "704f3e5437a8e8b1add74206453347fba16e11e4fb43a125d905c6147521d1e0"],
];
// The spans below are written as they are: a high credit revision keeps the server from rebuilding them.
insert("users", "hca_sub, username, display_name, email, role, timezone, created_at, credit_revision", users.map(([name, role, sub]) =>
  [q(`ident!mock${sub}`), q(name), q(name[0].toUpperCase() + name.slice(1)), q(`${name}@demo.test`), q(role), q(name === "ada" ? "Europe/Berlin" : "UTC"), "now() - interval '90 days'", 1000000].join(", ")));
const uid = (name) => `(SELECT id FROM users WHERE username = ${q(name)})`;
const device = (name) => `(SELECT id FROM devices WHERE user_id = ${uid(name)})`;

// Summer Games is verified by staff and Open Tools is not. rev and lou lead the first, kim reviews it and may make second
// looks, fay only does its fraud reviews. pat leads the second.
// boss is a member of neither, and pat can be invited to Summer Games.
const ADDRESS = "http://127.0.0.1:8788/callback";
out.push(`INSERT INTO programs (slug, name, about, verified, redirect_uris) VALUES
('games', 'Summer Games', 'Make a game.', TRUE, ARRAY[${q(ADDRESS)}]),
('tools', 'Open Tools', 'Make a tool.', FALSE, ARRAY[${q(ADDRESS)}]);`);
const program = (slug) => `(SELECT id FROM programs WHERE slug = ${q(slug)})`;
insert("program_members", "program_id, user_id, role, markers, guidelines_read", [["games", "rev", "lead", "{}", 1], ["games", "lou", "lead", "{}", 1],
  ["games", "kim", "reviewer", "{final}", 0], ["games", "fay", "fraud", "{}", 0], ["tools", "pat", "lead", "{}", 0]]
  .map(([slug, name, role, markers, read]) => [program(slug), uid(name), q(role), q(markers), read].join(", ")));
const FIELDS = [
  { id: "f1", label: "Does the demo run?", help: "Open it and try the main thing.", kind: "checkbox", options: [], required: true, archived: false },
  { id: "f2", label: "How finished is it?", help: "", kind: "select", options: ["Sketch", "Playable", "Polished"], required: false, archived: false },
  { id: "f3", label: "What did you check?", help: "Only the team sees this.", kind: "text", options: [], required: false, archived: false },
];
const GUIDELINES = "# Reviewing Summer Games\n\n1. Open the repository and the demo.\n2. Read what was flagged and what an honest reason would be.\n3. Say in your message what to change.";
const REPLIES = [{ name: "No demo", text: "The demo link does not open. Send it again with a working one." }];
out.push(`UPDATE programs SET fields = ${q(JSON.stringify(FIELDS))}, guidelines = ${q(GUIDELINES)}, guidelines_version = 1,
    replies = ${q(JSON.stringify(REPLIES))} WHERE slug = 'games';`);
// Connected as after the consent page. Nobody holds these tokens. ada and bo connected both programs.
insert("app_grants", "user_id, program_id, redirect_uri, expires_at, code_hash, code_expires_at, token_hash, scopes",
  [["games", "ada"], ["games", "bo"], ["games", "cy"], ["games", "dee"], ["tools", "ada"], ["tools", "bo"]].map(([slug, name]) =>
    [uid(name), program(slug), q(ADDRESS), "now() + interval '90 days'", q(`demo-code-${slug}-${name}`), "now()", q(`demo-token-${slug}-${name}`), "'{profile,read,review}'"].join(", ")));
insert("devices", "user_id, token_hash, name, os", ["ada", "bo", "cy", "dee"].map((name) => [uid(name), q(`demo-${name}`), q("laptop"), q("linux")].join(", ")));

const spans = [], events = [], commits = [], agent = [], seqs = {};
const event = (who, ts, kind, project, body) =>
  events.push([device(who), (seqs[who] = (seqs[who] ?? 0) + 1), ts, q(kind), project ? q(project) : "NULL", `${q(JSON.stringify(body))}::jsonb`, `to_timestamp(${ts + 30})`].join(", "));
/** One 60 bit mask: which of the last 60 seconds had input. */
const mask = (seconds) => seconds.reduce((bits, s) => bits | (1n << BigInt(s)), 0n).toString(16).padStart(15, "0");
const uneven = () => mask(Array.from({ length: 60 }, (_, s) => s).filter(() => random(4) === 0));
const every10 = () => mask([0, 10, 20, 30, 40, 50]);
const solid = () => mask(Array.from({ length: 60 }, (_, s) => s));

/** A sitting of counted time: `parts` are [kind, minutes]. */
function work(who, project, start, parts, input = uneven) {
  let t = start;
  for (const [kind, minutes] of parts) {
    const end = t + minutes * 60;
    spans.push([device(who), uid(who), t, end, q(project), q(kind), q("v11")].join(", "));
    for (let s = t + 60; s <= end; s += 60) event(who, s, "present", project, { input: input() });
    if (kind === "editing") for (let s = t + 400; s < end; s += 900 + random(600)) event(who, s, "file_save", project, {});
    if (kind === "typing") for (let s = t + 90; s < end; s += 120 + random(500)) event(who, s, "prompt", project, { words: 4 + random(60) });
    t = end + 60 + random(240);
  }
}
const commit = (who, project, sha, ts, files, added, removed) =>
  commits.push([uid(who), q(project), q(sha), ts, files, added, removed, device(who), q("commit"), ts, ts, ts - 600].join(", "));
const sha = () => Array.from({ length: 40 }, () => "0123456789abcdef"[random(16)]).join("");
const day = () => [["editing", 45 + random(40)], ["typing", 10 + random(15)], ["reading", 8 + random(12)], ["terminal", 10 + random(20)]];

for (const who of ["ada", "bo", "cy", "dee"]) event(who, at(13, 8), "backends", null, { focus: "x11", idle: "x11-screensaver" });

// ada: ordinary days with commits and saves. Nothing should be found.
for (const d of [11, 10, 8, 7, 5, 4, 3, 2]) {
  const start = at(d, 13) + random(3600);
  work("ada", "ada/orbit", start, day());
  for (let k = 0; k < 3; k++) commit("ada", "ada/orbit", sha(), start + 900 + k * 1500 + random(300), 1 + random(6), 20 + random(180), random(60));
  agent.push([device("ada"), uid("ada"), start + 600, start + 1500, q("ada/orbit")].join(", "));
}
// bo: an even beat for 90 minutes, then 30 minutes with input in every second, and one very large commit.
for (const d of [9, 7, 6]) work("bo", "bo/tide", at(d, 10), day());
work("bo", "bo/tide", at(4, 9), [["editing", 90]], every10);
work("bo", "bo/tide", at(3, 14), [["editing", 40]], solid);
work("bo", "bo/tide", at(2, 11), day());
commit("bo", "bo/tide", sha(), at(2, 11) + 1200, 214, 6400, 12);
commit("bo", "bo/tide", sha(), at(2, 11) + 2500, 2, 31, 4);
// cy and dee: the same stretches and the same commits.
const copied = [[10, 15], [9, 16], [8, 17], [6, 15], [5, 16], [4, 14]].flatMap(([d, h]) => [at(d, h), at(d, h) + 2700]);
copied.forEach((start, i) => {
  const [parts, id, state] = [[["editing", 25], ["terminal", 10]], sha(), seed];
  for (const who of ["cy", "dee"]) {
    seed = state; // the same pauses, so the same milliseconds
    work(who, `${who}/maze`, start + 0.125, parts);
    if (i % 2 === 0) commit(who, `${who}/maze`, id, start + 1200, 3, 90, 8);
  }
});

insert("spans", "device_id, user_id, start_ts, end_ts, project, class, rule", spans);
insert("agent_spans", "device_id, user_id, start_ts, end_ts, project", agent);
insert("events", "device_id, seq, ts, kind, project, body, received_at", events);
insert("commits", "user_id, project, sha, ts, files, added, removed, device_id, via, authored_at, committed_at, not_before", commits);
out.push(`INSERT INTO projects (user_id, id, repo_url, first_seen, last_seen)
SELECT user_id, project, 'https://github.com/' || project, min(start_ts), max(end_ts) FROM spans GROUP BY user_id, project;`);
out.push("UPDATE devices SET event_count = (SELECT count(*) FROM events e WHERE e.device_id = devices.id);");

// Proof: two sets of pictures waiting for bo, one request dee let run out. The pictures are plain coloured drawings.
const chunk = (type, data) => {
  const body = Buffer.concat([Buffer.from(type), data]);
  const [length, crc] = [Buffer.alloc(4), Buffer.alloc(4)];
  length.writeUInt32BE(data.length);
  crc.writeUInt32BE(crc32(body));
  return Buffer.concat([length, body, crc]);
};
function png(n) {
  const [w, h] = [480, 270], rows = [];
  for (let y = 0; y < h; y++) {
    const row = Buffer.alloc(1 + w * 3);
    for (let x = 0; x < w; x++) {
      const line = y > 50 && y % 22 < 9 && x > 140 && x < 180 + ((Math.floor(y / 22) * 47 + n * 61) % 270);
      const rgb = y < 30 ? [45, 45, 51] : line ? [232, 129, 63] : x < 110 ? [28 + n * 3, 28, 40] : [34, 34, 39];
      row.set(rgb, 1 + x * 3);
    }
    rows.push(row);
  }
  const head = Buffer.alloc(13);
  head.writeUInt32BE(w, 0);
  head.writeUInt32BE(h, 4);
  head.set([8, 2], 8);
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk("IHDR", head), chunk("IDAT", deflateSync(Buffer.concat(rows))), chunk("IEND", Buffer.alloc(0))]);
}
function request(id, who, reason, daysAgo, hour, pictures) {
  const start = at(daysAgo, hour);
  const sent = pictures > 0;
  out.push(`INSERT INTO proof_requests (id, user_id, device_id, reason, day, start_ts, end_ts, due_ts, sent_at) VALUES
(${id}, ${uid(who)}, ${device(who)}, ${q(reason)}, to_timestamp(${start})::date, ${start}, ${start + 1800}, ${sent ? start + 7 * DAY : today - DAY}, ${sent ? "now() - interval '1 day'" : "NULL"});`);
  const folder = join(proofDir, String(id));
  mkdirSync(folder, { recursive: true });
  const rows = [];
  for (let i = 0; i < pictures; i++) {
    const ms = (start + 60 + i * 10 + (i > 7 ? 240 : 0)) * 1000;
    const bytes = png(i);
    writeFileSync(join(folder, String(ms)), bytes);
    rows.push([id, ms, bytes.length, q("image/png")].join(", "));
  }
  if (rows.length) insert("proof_pictures", "request_id, at_ms, bytes, mime", rows);
}
request(9001, "bo", "regular_input", 4, 9.25, 12);
request(9002, "bo", "dense_input", 3, 14, 6);
request(9003, "dee", "random", 8, 17, 0);
// Keeps the background tick from drawing further requests while you try things.
out.push("UPDATE users SET proof_since = extract(epoch FROM now()), proof_checked = extract(epoch FROM now()) + 2592000 WHERE username IN ('bo', 'dee');");

console.log(`BEGIN;\n${out.join("\n")}\nCOMMIT;`);
