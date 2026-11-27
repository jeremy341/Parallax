import type { Buckets } from "./types";

export interface EvidencePacket {
  id: string;
  project: string;
  start: number;
  end: number;
  status: "draft" | "submitted" | "revoked" | "expired";
  created_at: number;
  submitted_at: number | null;
  expires_at: number | null;
  reviewer_username: string | null;
  program_slug: string | null;
  snapshot_hash: string;
  snapshot: {
    accounting?: { buckets?: Buckets; [key: string]: unknown };
    buckets?: Buckets;
    counted_s?: number;
    credit_rule?: string;
    accounting_revision?: string;
    [key: string]: unknown;
  };
  decision?: { decision: string; reason: string; supported_seconds?: number | null; [key: string]: unknown } | null;
  acceptance?: AcceptanceRecord | null;
}
export interface AcceptanceRecord {
  external_record_id: string;
  status: "confirmed" | "unverified" | "rejected";
  weighted_projects: number;
  accepted_seconds: number;
  confirmation_source: string;
  revision: number;
  packet_id?: string;
  project?: string;
  [key: string]: unknown;
}
export interface Acceptance {
  truncated?: boolean;
  records: AcceptanceRecord[];
  totals: { weighted_projects: number; accepted_seconds: number; accepted_hours: number; confirmed_records: number };
  coverage: string;
  counting_rule_status: string;
}
export interface Privacy {
  retention_days: number;
  choices: number[];
  retained_from: number | null;
  description: string;
}

