/** Parallax-owned metadata projection for OpenCode-like lifecycle events.
 * Raw provider objects and prompt/output text MUST NOT be queued; this function
 * projects allowlisted scalar values before detached bounded snapshotting.
 * It is a preparation primitive; native event delivery is a separate, future
 * authenticated collector integration.
 */
import { types } from 'node:util';
import { snapshotParallaxPayload } from './snapshot.ts';

const ALLOWED_EVENTS = new Set([
  'session.start', 'session.end', 'turn.start', 'turn.end',
  'tool.start', 'tool.end', 'model.change', 'subagent.start', 'subagent.end',
]);

function ownField(value: unknown, name: string): unknown {
  if (!value || typeof value !== 'object' || types.isProxy(value)) return undefined;
  const descriptor = Object.getOwnPropertyDescriptor(value, name);
  return descriptor && 'value' in descriptor ? descriptor.value : undefined;
}

function boundedText(value: unknown, max: number): string | undefined {
  return typeof value === 'string' && value.length > 0 && value.length <= max ? value : undefined;
}

export interface ParallaxAgentMetadata {
  schemaVersion: 1;
  eventType: string;
  sessionId?: string;
  turnId?: string;
  toolName?: string;
  model?: string;
  provider?: string;
  observedAtMs?: number;
  actor: 'agent' | 'human' | 'tool' | 'unknown';
  completeness: 'partial';
}

export function projectOpenCodeMetadata(input: unknown): ParallaxAgentMetadata | undefined {
  const eventType = boundedText(ownField(input, 'type'), 40);
  if (!eventType || !ALLOWED_EVENTS.has(eventType)) return undefined;
  const actor = ownField(input, 'actor');
  const observedAtMs = ownField(input, 'observedAtMs');
  const output: ParallaxAgentMetadata = {
    schemaVersion: 1,
    eventType,
    actor: actor === 'agent' || actor === 'human' || actor === 'tool' ? actor : 'unknown',
    completeness: 'partial',
  };
  for (const key of ['sessionId', 'turnId', 'toolName', 'model', 'provider'] as const) {
    const value = boundedText(ownField(input, key), key === 'sessionId' ? 256 : 100);
    if (value) output[key] = value;
  }
  if (typeof observedAtMs === 'number' && Number.isFinite(observedAtMs) && observedAtMs >= 0) {
    output.observedAtMs = observedAtMs;
  }
  return snapshotParallaxPayload(output) as ParallaxAgentMetadata;
}
