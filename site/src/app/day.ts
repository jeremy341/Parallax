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
function windowHours(list: Period[]): [number, number] {
  if (!list.length) return [0, 24];
  return [Math.floor(list[0].start_h), Math.ceil(Math.max(...list.map((slice) => slice.end_h)))];
}

export function clock(hours: number, showSeconds = false): string {
  const seconds = Math.round(hours * 3600);
  const pad = (value: number) => String(value).padStart(2, "0");
  const hhmm = `${pad(Math.floor(seconds / 3600))}:${pad(Math.floor(seconds / 60) % 60)}`;
  return showSeconds ? `${hhmm}:${pad(seconds % 60)}` : hhmm;
}

export function splitSeconds(list: Pick<Segment, "start_h" | "end_h" | "counted" | "agent">[]) {
  const seconds = { solo: 0, together: 0, agentOnly: 0 };
  for (const slice of list) {
    const length = (slice.end_h - slice.start_h) * 3600;
    if (slice.counted) seconds[slice.agent ? "together" : "solo"] += length;
    else if (slice.agent) seconds.agentOnly += length;
  }
  return { solo: Math.round(seconds.solo), together: Math.round(seconds.together), agentOnly: Math.round(seconds.agentOnly) };
}

export type TimelineState = "solo" | "together" | "agentOnly" | "counted" | "idle" | "unknown";
export type TimelineSegment = Pick<Segment, "start_h" | "end_h" | "counted" | "agent"> & { state: TimelineState };

/** The inputs are intervals. A gap stays unknown unless an idle interval was explicitly supplied. */
export function timelineSegments(counted: TodaySpan[], agent?: Period[], idle: Period[] = []) {
  const activity = segments(counted, undefined, agent);
  const reported = [...activity, ...idle].sort((a, b) => a.start_h - b.start_h);
  const [start, end] = windowHours(reported);
  const slices: TimelineSegment[] = [];
  if (!reported.length) return { start, end, slices };

  const edges = [...new Set([start, end, ...reported.flatMap((slice) => [slice.start_h, slice.end_h])])].sort((a, b) => a - b);
  let activityIndex = 0;
  for (let i = 0; i + 1 < edges.length; i++) {
    const [start_h, end_h] = [edges[i], edges[i + 1]];
    while (activityIndex < activity.length && activity[activityIndex].end_h <= start_h) activityIndex++;
    const current = activity[activityIndex];
    const covered = current && current.start_h <= start_h ? current : undefined;
    const counted = covered?.counted ?? null;
    const running = covered?.agent ?? (agent === undefined ? undefined : false);
    const state = counted
      ? running === undefined ? "counted" : running ? "together" : "solo"
      : running ? "agentOnly" : covers(idle, start_h) ? "idle" : "unknown";
    slices.push({ start_h, end_h, counted, agent: running, state });
  }
  return { start, end, slices };
}

export const lengthSeconds = (list: Period[]) => Math.round(list.reduce((sum, p) => sum + (p.end_h - p.start_h) * 3600, 0));
