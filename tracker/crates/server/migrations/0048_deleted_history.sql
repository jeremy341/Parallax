-- What a person deleted from their own history, kept so an upload or an import cannot bring it back: times and project
-- ids, nothing of what was there.
--   range        a span of days, cut off at the moment it was deleted; from_day and to_day are for imports by day
--   project      one project id, everything up to end_ts
--   held, held_agent
--                time that went with a deletion. Credit worked out again may not give it to anything else.
CREATE TABLE deleted_history (
    id BIGSERIAL PRIMARY KEY,
    user_id BIGINT NOT NULL REFERENCES users ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('range', 'project', 'held', 'held_agent')),
    project TEXT,
    start_ts DOUBLE PRECISION,
    end_ts DOUBLE PRECISION NOT NULL,
    from_day DATE,
    to_day DATE,
    at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX deleted_history_user ON deleted_history (user_id);
