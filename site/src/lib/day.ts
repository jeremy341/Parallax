// Numbers about the exported day, shared by the sections that show them.
import day from "../data/day.json";

export { day };

export const hm = (s: number) => {
  const m = Math.round(s / 60);
  return m < 60 ? `${m}m` : `${Math.floor(m / 60)}h ${String(m % 60).padStart(2, "0")}m`;
};

// The `input` field of a real `present` event: 15 hex digits; bit i set means input in second i of that minute.
export const inputHex = "0000000000ff8f3";
