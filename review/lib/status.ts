// What each status is called, for the queue and the desk.
import type { Tone } from "@/components/ui";
import type { Outcome, Status } from "./types";

export const STATUS: Record<Status, [string, Tone]> = {
  waiting: ["Waiting", "neutral"],
  second_look: ["Second look", "accent"],
  ban_proposed: ["Ban proposed", "danger"],
  approved: ["Approved", "success"],
  rejected: ["Not accepted", "danger"],
  changes: ["Changes asked", "warning"],
  withdrawn: ["Withdrawn", "neutral"],
};

export const OUTCOME: Record<Outcome, [string, Tone]> = {
  approved: ["Approved", "success"], changes: ["Changes asked", "warning"], rejected: ["Not accepted", "danger"], ban: ["Ban", "danger"],
};
