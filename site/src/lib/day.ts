// Numbers about the exported day, shared by the sections that show them.
import day from "../data/day.json";

export { day };

export const hm = (s: number) => {
  const m = Math.round(s / 60);
  return m < 60 ? `${m}m` : `${Math.floor(m / 60)}h ${String(m % 60).padStart(2, "0")}m`;
};

export const loggedNotCounted = day.spanSeconds - day.countedSeconds - day.noRecordSeconds;

// What the rule's span classes mean, in plain words.
export const classNames: Record<string, string> = {
  typing: "Typing (estimate)",
  reading: "Reading (estimate)",
  bridge: "Short gaps joined",
  trip: "Quick trips away",
  editing: "Editing",
  testing: "Testing",
};

// The `input` field of a real `present` event: 15 hex digits; bit i set means input in second i of that minute.
export const inputHex = "0000000000ff8f3";
const bits = BigInt(`0x${inputHex}`);
export const seconds = Array.from({ length: 60 }, (_, i) => ((bits >> BigInt(i)) & 1n) === 1n);
export const activeSeconds = seconds.filter(Boolean).length;
