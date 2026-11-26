// Today cut into segments in which nothing changes, so one selection reads the same moment on every lane.
import type { Period, TodaySpan } from "./types";

export interface Segment {
  start_h: number;
  end_h: number;
  counted: TodaySpan | null;
  you: boolean | undefined; // undefined: not reported
  agent: boolean | undefined;
}

const covers = (list: Period[], at: number) => list.some((p) => p.start_h <= at && at < p.end_h);

/** Segments in order. Stretches where no lane has anything are left out. */
export function segments(counted: TodaySpan[], you?: Period[], agent?: Period[]): Segment[] {
  const all: Period[] = [...counted, ...(you ?? []), ...(agent ?? [])];
  const edges = [...new Set(all.flatMap((p) => [p.start_h, p.end_h]))].sort((a, b) => a - b);
  const out: Segment[] = [];
  for (let i = 0; i + 1 < edges.length; i++) {
    const [start_h, end_h] = [edges[i], edges[i + 1]];
    const middle = (start_h + end_h) / 2;
    const next: Segment = {
      start_h,
      end_h,
      counted: counted.find((p) => p.start_h <= middle && middle < p.end_h) ?? null,
      you: you && covers(you, middle),
      agent: agent && covers(agent, middle),
    };
    if (!next.counted && !next.you && !next.agent) continue;
    const last = out[out.length - 1];
    if (last && last.end_h === start_h && last.counted === next.counted && last.you === next.you && last.agent === next.agent) last.end_h = end_h;
    else out.push(next);
  }
  return out;
}

/** The whole hours to show: from the hour before the first activity to the hour after the last. */
export function window_h(list: Segment[]): [number, number] {
  if (!list.length) return [0, 24];
  return [Math.floor(list[0].start_h), Math.min(24, Math.ceil(list[list.length - 1].end_h))];
}

/** 8.1 -> "08:06" */
export function clock(hours: number): string {
  const minutes = Math.min(1440, Math.max(0, Math.round(hours * 60)));
  return `${String(Math.floor(minutes / 60)).padStart(2, "0")}:${String(minutes % 60).padStart(2, "0")}`;
}

export const lengthSeconds = (list: Period[]) => Math.round(list.reduce((sum, p) => sum + (p.end_h - p.start_h) * 3600, 0));
