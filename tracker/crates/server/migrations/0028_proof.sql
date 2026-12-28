-- Proof: an account that asked to be checked is asked for pictures of a few short stretches of its counted time. The
-- pictures are files under PARALLAX_PROOF_DIR, never rows. Nothing here changes counted time or trust.
-- 0027 is taken by app grants, which may land before or after this one.
ALTER TABLE users ADD COLUMN proof_since DOUBLE PRECISION;  -- when the account turned checks on; NULL means off
ALTER TABLE users ADD COLUMN proof_checked DOUBLE PRECISION; -- the last look for stretches to ask about
ALTER TABLE users ADD COLUMN proof_drawn DATE;               -- the last day a random check was drawn for

CREATE TABLE proof_requests (
    id BIGSERIAL PRIMARY KEY,
    user_id BIGINT NOT NULL REFERENCES users ON DELETE CASCADE,
    device_id BIGINT NOT NULL REFERENCES devices ON DELETE CASCADE,
    reason TEXT NOT NULL CHECK (reason IN ('unbroken_input', 'dense_input', 'overlap', 'no_output', 'random')),
    day DATE NOT NULL,
    start_ts DOUBLE PRECISION NOT NULL,
    end_ts DOUBLE PRECISION NOT NULL CHECK (end_ts > start_ts),
    due_ts DOUBLE PRECISION NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    sent_at TIMESTAMPTZ,
    decision TEXT CHECK (decision IN ('ok', 'not_ok')),
    note TEXT CHECK (char_length(note) <= 2000),
    decided_at TIMESTAMPTZ,
    decided_by BIGINT REFERENCES users ON DELETE SET NULL,
    purged_at TIMESTAMPTZ,
    UNIQUE (user_id, reason, day)
);
CREATE INDEX proof_requests_user ON proof_requests (user_id, id DESC);

CREATE TABLE proof_pictures (
    request_id BIGINT NOT NULL REFERENCES proof_requests ON DELETE CASCADE,
    at_ms BIGINT NOT NULL,
    bytes INTEGER NOT NULL CHECK (bytes > 0),
    mime TEXT NOT NULL CHECK (mime IN ('image/png', 'image/jpeg')),
    PRIMARY KEY (request_id, at_ms)
);
