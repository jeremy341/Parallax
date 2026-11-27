-- Private routine history and explicit, immutable project submissions.
ALTER TABLE users ADD COLUMN retention_days INT NOT NULL DEFAULT 365 CHECK (retention_days IN (30, 90, 180, 365));
ALTER TABLE users ADD COLUMN retained_from DOUBLE PRECISION NOT NULL DEFAULT 0;
ALTER TABLE users ADD COLUMN retention_checked_at TIMESTAMPTZ;

CREATE TABLE evidence_packets (
    id TEXT PRIMARY KEY,
    user_id BIGINT NOT NULL REFERENCES users ON DELETE CASCADE,
    project TEXT NOT NULL,
    start_ts DOUBLE PRECISION NOT NULL,
    end_ts DOUBLE PRECISION NOT NULL,
    reviewer_id BIGINT REFERENCES users ON DELETE SET NULL,
    program_id BIGINT REFERENCES programs ON DELETE SET NULL,
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft','submitted','revoked','expired')),
    snapshot JSONB NOT NULL,
    snapshot_hash TEXT NOT NULL,
    claimed_seconds DOUBLE PRECISION NOT NULL CHECK (claimed_seconds >= 0 AND claimed_seconds < 'Infinity'::float8),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    submitted_at TIMESTAMPTZ,
    expires_at TIMESTAMPTZ NOT NULL DEFAULT now() + interval '7 days',
    revoked_at TIMESTAMPTZ,
    CHECK (end_ts > start_ts AND end_ts - start_ts <= 92 * 86400),
    CHECK (reviewer_id IS NULL OR reviewer_id <> user_id)
);
CREATE INDEX evidence_owner ON evidence_packets(user_id, created_at DESC);
CREATE INDEX evidence_reviewer ON evidence_packets(reviewer_id, expires_at) WHERE status = 'submitted';
CREATE INDEX evidence_program ON evidence_packets(program_id, expires_at) WHERE status = 'submitted';
CREATE INDEX evidence_expiry ON evidence_packets(expires_at);

CREATE TABLE evidence_decisions (
    id BIGSERIAL PRIMARY KEY,
    packet_id TEXT NOT NULL REFERENCES evidence_packets ON DELETE CASCADE,
    actor_id BIGINT REFERENCES users ON DELETE SET NULL,
    program_key_id BIGINT REFERENCES api_keys ON DELETE SET NULL,
    decision TEXT NOT NULL CHECK (decision IN ('accepted','rejected','needs_changes')),
    reason TEXT NOT NULL CHECK (char_length(reason) BETWEEN 1 AND 2000),
    supported_seconds DOUBLE PRECISION CHECK (supported_seconds >= 0 AND supported_seconds < 'Infinity'::float8),
    at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX evidence_decision_packet ON evidence_decisions(packet_id, id DESC);

-- An external DB record can contribute at most once across every program and packet.
CREATE TABLE acceptance_records (
    external_record_id TEXT PRIMARY KEY CHECK (char_length(external_record_id) BETWEEN 1 AND 200),
    packet_id TEXT NOT NULL UNIQUE REFERENCES evidence_packets ON DELETE CASCADE,
    program_id BIGINT NOT NULL REFERENCES programs ON DELETE CASCADE,
    current_revision INT NOT NULL DEFAULT 1
);
CREATE INDEX acceptance_packet ON acceptance_records(packet_id);
CREATE TABLE acceptance_revisions (
    external_record_id TEXT NOT NULL REFERENCES acceptance_records ON DELETE CASCADE,
    revision INT NOT NULL CHECK (revision > 0),
    status TEXT NOT NULL CHECK (status IN ('confirmed','unverified','rejected')),
    weighted_projects DOUBLE PRECISION NOT NULL CHECK (weighted_projects >= 0 AND weighted_projects < 'Infinity'::float8),
    accepted_seconds DOUBLE PRECISION NOT NULL CHECK (accepted_seconds >= 0 AND accepted_seconds < 'Infinity'::float8),
    confirmation_source TEXT NOT NULL CHECK (char_length(confirmation_source) BETWEEN 1 AND 1000),
    actor_id BIGINT REFERENCES users ON DELETE SET NULL,
    program_key_id BIGINT REFERENCES api_keys ON DELETE SET NULL,
    at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (external_record_id, revision)
);

-- Prior false values did not record an explicit publication choice. Require fresh opt-in.
ALTER TABLE projects ALTER COLUMN hidden SET DEFAULT TRUE;
UPDATE projects SET hidden=TRUE;
ALTER TABLE users ALTER COLUMN show_ai_tools SET DEFAULT FALSE;
