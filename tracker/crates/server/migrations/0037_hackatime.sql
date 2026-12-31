-- A person's own Hackatime account: import from it, and (only if they turn it on) send counted time to it. The key is
-- stored as it is, like the webhook secrets, because it has to be sent with every request. No route returns it.
CREATE TABLE hackatime_accounts (
    user_id BIGINT PRIMARY KEY REFERENCES users ON DELETE CASCADE,
    api_key TEXT NOT NULL CHECK (char_length(api_key) BETWEEN 8 AND 200),
    send BOOLEAN NOT NULL DEFAULT FALSE,
    -- Nothing counted before this is sent.
    send_since DOUBLE PRECISION,
    stopped_reason TEXT,
    attempts INT NOT NULL DEFAULT 0,
    next_attempt_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    leased_until TIMESTAMPTZ,
    last_sent_at TIMESTAMPTZ,
    last_error TEXT,
    last_import_at TIMESTAMPTZ
);

-- What Hackatime said, kept apart from anything Parallax counts.
CREATE TABLE hackatime_days (
    user_id BIGINT NOT NULL REFERENCES users ON DELETE CASCADE,
    day DATE NOT NULL,
    project TEXT NOT NULL,
    seconds DOUBLE PRECISION NOT NULL CHECK (seconds >= 0),
    source TEXT NOT NULL CHECK (source IN ('api', 'file')),
    PRIMARY KEY (user_id, day, project)
);

-- Stretches of time Hackatime has accepted, so none is sent twice.
CREATE TABLE hackatime_sent (
    user_id BIGINT NOT NULL REFERENCES users ON DELETE CASCADE,
    start_ts DOUBLE PRECISION NOT NULL,
    end_ts DOUBLE PRECISION NOT NULL
);
CREATE INDEX hackatime_sent_user ON hackatime_sent (user_id, end_ts);
