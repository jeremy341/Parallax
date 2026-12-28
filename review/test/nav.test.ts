import { describe, expect, test } from "bun:test";
import { activeItem, isDeskPath, navFor, submissionHref } from "@/lib/nav";
import type { Marker, Role, You } from "@/lib/types";

function you(role: Role, markers: Marker[] = []): You {
  const lead = role === "lead";
  const review = role !== "fraud" && !markers.includes("no_review");
  const final = review && (lead || markers.includes("final"));
  return { username: "a", name: null, role, markers, can: { review, final, fraud: lead || role === "fraud" || markers.includes("final"), lead } };
}
const ids = (who: You) => navFor(who).map((item) => item.id);

describe("links by role", () => {
  test("a lead gets all of them", () => expect(ids(you("lead"))).toHaveLength(16));
  test("a reviewer gets the queues and records, the team and their replies of the program's", () => {
    expect(ids(you("reviewer"))).toEqual(["queue", "reviewed", "appeals", "stats", "log", "guidelines", "team", "replies"]);
  });
  test("final adds second looks and fraud reviews", () => {
    expect(ids(you("reviewer", ["final"]))).toEqual(["queue", "reviewed", "fraud-reviews", "spot-check", "appeals", "stats", "log", "guidelines", "team", "replies"]);
  });
  test("a fraud reviewer gets fraud reviews only", () => expect(ids(you("fraud"))).toEqual(["fraud-reviews"]));
  test("no_review takes second looks away", () => expect(ids(you("lead", ["no_review"]))).not.toContain("spot-check"));
});

test("the active link follows the address", () => {
  expect(activeItem("/jam", "jam")?.id).toBe("queue");
  expect(activeItem("/jam/s/4", "jam")?.id).toBe("queue");
  expect(activeItem("/jam/spot-check", "jam")?.id).toBe("spot-check");
  expect(activeItem("/other", "jam")).toBeUndefined();
  expect(isDeskPath("/jam/s/4")).toBe(true);
  expect(isDeskPath("/jam/stats")).toBe(false);
  expect(submissionHref("jam", 4, "second_look")).toBe("/jam/s/4?show=second_look");
});
