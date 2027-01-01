import assert from "node:assert/strict";
import { test } from "node:test";
import { compact, costText, money, planCents } from "../src/app/ai-usage.ts";

test("no price is said, never $0", () => {
  assert.equal(money(null), "No price");
  assert.equal(money(0), "$0.00");
  assert.equal(money(0.004), "under $0.01");
  assert.equal(money(1234.5), "$1,234.50");
  assert.equal(costText({ cost_usd: null, unpriced_tokens: 10 }), "No price");
  assert.equal(costText({ cost_usd: 2, unpriced_tokens: 10 }), "$2.00 + no price");
  assert.equal(costText({ cost_usd: 2, unpriced_tokens: 0 }), "$2.00");
});

test("large counts are shortened", () => {
  assert.equal(compact(950), "950");
  assert.equal(compact(3_120_000), "3.1M");
});

test("a plan price is whole cents, and empty forgets it", () => {
  assert.equal(planCents("20"), 2000);
  assert.equal(planCents("19.99"), 1999);
  assert.equal(planCents(" "), null);
  assert.equal(planCents("-1"), undefined);
  assert.equal(planCents("200000"), undefined);
  assert.equal(planCents("x"), undefined);
});
