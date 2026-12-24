// The made-up hour the overview timeline draws, shared by its markup and its script.
export const duration = 60;
export const initialMinute = 24;

export type Track = "human" | "assisted" | "agent";

export const intervals: { kind: Track; start: number; end: number; label: string; anchor?: true }[] = [
  { kind: "human", start: 2, end: 11, label: "Edit a file" },
  { kind: "human", start: 21, end: 32, label: "Edit a different file", anchor: true },
  { kind: "human", start: 50, end: 57, label: "Check the changes" },
  { kind: "assisted", start: 11, end: 16, label: "Write a prompt" },
  { kind: "assisted", start: 41, end: 50, label: "Review the agent’s reply" },
  { kind: "agent", start: 16, end: 41, label: "Agent runs its turn", anchor: true },
];

export const tracks = {
  human: "Human work",
  assisted: "AI-assisted work",
  agent: "Agent runtime",
};

export const activeAt = (minute: number) => intervals.filter(({ start, end }) => start <= minute && minute < end);

export function clock(minute: number) {
  return minute === duration ? "11:00" : `10:${String(minute).padStart(2, "0")}`;
}

export const position = (minute: number) => `${minute / duration * 100}%`;

export const readingAt = (minute: number) =>
  activeAt(minute).map(({ kind, label }) => `${tracks[kind]}: ${label}`).join(". ") || "No activity at this time";
