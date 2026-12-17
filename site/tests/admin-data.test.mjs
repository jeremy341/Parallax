import assert from "node:assert/strict";
import test from "node:test";
import * as adminData from "../src/app/staff/admin-data.ts";

test("the admin mutation guard allows only one action at a time", () => {
  assert.equal(typeof adminData.beginAdminMutation, "function");
  const active = new Set();

  assert.equal(adminData.beginAdminMutation(active, "role:ada"), true);
  assert.equal(adminData.beginAdminMutation(active, "revoke:key-1"), false);
  assert.equal(adminData.beginAdminMutation(active, "role:ada"), false);
  assert.deepEqual([...active], ["role:ada"]);
});
