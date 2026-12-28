import type { Marker, Role } from "./types";

export const ROLE_LABEL: Record<Role, string> = { lead: "Lead", reviewer: "Reviewer", fraud: "Fraud reviewer" };

/** Whether somebody besides this person can confirm a decision, and confirm a proposed ban. */
export function cover(members: { username: string; role: Role; markers: Marker[] }[], username: string) {
  const others = members.filter((m) => m.username !== username && m.role !== "fraud" && !m.markers.includes("no_review"));
  return { confirm: others.some((m) => m.role === "lead" || m.markers.includes("final")), ban: others.some((m) => m.role === "lead") };
}

export const NOBODY_CONFIRMS = "Nobody else can confirm decisions yet. Invite a reviewer.";
