// Today cut into segments in which nothing changes, so one selection reads the same moment on every lane.
import type { Period, TodaySpan } from "./types";

interface Segment {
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

export const lengthSeconds = (list: Period[]) => Math.round(list.reduce((sum, p) => sum + (p.end_h - p.start_h) * 3600, 0));
