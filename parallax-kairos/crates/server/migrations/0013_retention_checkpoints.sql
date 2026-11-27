-- Derived state at the raw-history boundary, not an old event or a new chain member.
-- Focus is unbounded; every other credit lookback fits inside the 48-hour raw allowance.
CREATE TABLE retention_focus (
    device_id BIGINT PRIMARY KEY REFERENCES devices ON DELETE CASCADE,
    checkpoint_ts DOUBLE PRECISION NOT NULL CHECK (checkpoint_ts > 0 AND checkpoint_ts < 'Infinity'::float8),
    class TEXT NOT NULL,
    project TEXT
);
