// The day the home page draws. It is made up, and the page says so: clock hours and two figures in the shape of a day
// under the current rule. Change a number here and the columns, their labels and the figures beside them follow.
export const exampleDay = {
  /** The first column's clock hour. */
  from: 9,
  /** Counted minutes in each hour from then on: 60 at most. */
  minutes: [22, 41, 53, 12, 0, 34, 49, 27, 9],
  /** The agent's running time over the day, in minutes. It is never added to the counted ones. */
  agentMinutes: 165,
};

export const exampleCountedSeconds = exampleDay.minutes.reduce((sum, minutes) => sum + minutes * 60, 0);
export const exampleAgentSeconds = exampleDay.agentMinutes * 60;

/** "09:00" for the hour that starts the column `index` places after the first. */
export const exampleClock = (index: number) => `${String(exampleDay.from + index).padStart(2, "0")}:00`;
