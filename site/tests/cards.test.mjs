import assert from "node:assert/strict";
import { test } from "node:test";
import { cardCode, offeredCards } from "../src/app/cards.ts";

test("a card of something switched off is not offered", () => {
  assert.deepEqual(offeredCards({ languages: false, activity: true }).map((c) => c.id), ["totals", "year"]);
  assert.deepEqual(offeredCards({ languages: false, activity: false }).map((c) => c.id), ["totals"]);
});

test("the code to copy points at the card and says what it is", () => {
  assert.equal(cardCode("https://p.example", "ada", "totals", "auto").markdown, "![ada's coding time on Parallax](https://p.example/card/ada/totals.svg)");
  assert.equal(cardCode("https://p.example", "ada", "year", "dark").html, '<img src="https://p.example/card/ada/year.svg?theme=dark" alt="ada\'s last year on Parallax">');
});
