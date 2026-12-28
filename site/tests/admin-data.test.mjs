import assert from "node:assert/strict";
import test from "node:test";
import * as adminData from "../src/app/staff/admin-data.ts";

test("a program's line on /admin gives its date, whether it is verified and its leads", () => {
  assert.deepEqual(adminData.programLine("Created 2026-12-01 10:00 UTC · Verified · Leads: ada  bo "), { createdAt: "2026-12-01 10:00", verified: true, leads: "ada bo" });
  assert.deepEqual(adminData.programLine("Created 2026-12-01 10:00 UTC · Not verified · Leads: none").verified, false);
});

test("the admin mutation guard allows only one action at a time", () => {
  assert.equal(typeof adminData.beginAdminMutation, "function");
  const active = new Set();

  assert.equal(adminData.beginAdminMutation(active, "role:ada"), true);
  assert.equal(adminData.beginAdminMutation(active, "revoke:key-1"), false);
  assert.equal(adminData.beginAdminMutation(active, "role:ada"), false);
  assert.deepEqual([...active], ["role:ada"]);
});
