import type { ProofRequest, ProofStatus } from './types';

export const STATUS_WORDS: Record<ProofStatus, string> = {
  open: 'Open',
  sent: 'Sent',
  ok: 'Looks fine',
  not_ok: "Doesn't match",
  missed: 'Missed',
  not_reviewed: 'Not reviewed'
};

export const STATUS_TONES: Record<ProofStatus, 'neutral' | 'ok' | 'warn'> = {
  open: 'warn',
  sent: 'neutral',
  ok: 'ok',
  not_ok: 'warn',
  missed: 'neutral',
  not_reviewed: 'neutral'
};

export const dayWords = (ms: number): string => new Date(ms).toLocaleDateString('en-US', { month: 'short', day: 'numeric' });

const clock = (ms: number) => new Date(ms).toLocaleTimeString('en-US', { hour: 'numeric', minute: '2-digit' });

/** "Dec 26, 2:00 PM to 2:30 PM" */
export const askedWords = (r: Pick<ProofRequest, 'start_ms' | 'end_ms'>): string => `${dayWords(r.start_ms)}, ${clock(r.start_ms)} to ${clock(r.end_ms)}`;

export const minuteCount = (ms: number): number => Math.max(1, Math.round(ms / 60_000));

export const minuteWords = (ms: number): string => (minuteCount(ms) === 1 ? '1 minute' : `${minuteCount(ms)} minutes`);
