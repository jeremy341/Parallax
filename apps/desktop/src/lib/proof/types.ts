/** Proof requests (`tracker/docs/proof.md`), as `src-tauri/src/recorder/proof.rs` passes them on. Times are Unix ms. */
import type { TimeRange } from '$lib/recording/types';

export type ProofStatus = 'open' | 'sent' | 'ok' | 'not_ok' | 'missed' | 'not_reviewed';

export type ProofRequest = {
  id: number;
  /** What the server noticed, or that it is a random check */
  why: string;
  start_ms: number;
  end_ms: number;
  due_ms: number;
  status: ProofStatus;
  /** The reviewer's */
  note: string | null;
  /** How many pictures the server has */
  pictures: number;
};

export type Sending = { id: number; sent: number; total: number; done: boolean; error: string | null };

export type Checks = {
  /** `unsupported`: the server or the tracker has no proof requests, so nothing about them is shown */
  state: 'ok' | 'signed_out' | 'unsupported';
  on: boolean;
  requests: ProofRequest[];
  sending: Sending | null;
};

/** What would be sent for a request right now. */
export type Prepared = {
  id: number;
  /** Changes with the pictures and with what is covered on them. Only what was looked at is sent. */
  version: string;
  /** When each picture was taken */
  pictures: number[];
  /** Of the minutes asked for: what the pictures show, what was cut and what was never captured */
  covered_ms: number;
  cut_ms: number;
  missing_ms: number;
  /** Where the pictures are from, and the part of each that lies in the minutes asked for */
  recordings: { id: string; name: string; range: TimeRange }[];
  /** Recordings left out because their cuts cannot be read */
  unreadable: number;
};
