-- One Slack account per person, linked by a code from the dashboard.
CREATE TABLE slack_links (
    user_id BIGINT PRIMARY KEY REFERENCES users ON DELETE CASCADE,
    team_id TEXT NOT NULL,
    slack_user_id TEXT NOT NULL,
    -- The evening summary, sent only to them.
    daily BOOLEAN NOT NULL DEFAULT FALSE,
    daily_sent_on DATE,
    daily_tries INT NOT NULL DEFAULT 0,
    linked_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (team_id, slack_user_id)
);

CREATE TABLE slack_link_codes (
    code_hash TEXT PRIMARY KEY,
    user_id BIGINT NOT NULL UNIQUE REFERENCES users ON DELETE CASCADE,
    expires_at TIMESTAMPTZ NOT NULL
);

-- Signatures of requests already answered, so a captured one can't be played again inside the five minutes.
CREATE TABLE slack_seen (
    signature TEXT PRIMARY KEY,
    at TIMESTAMPTZ NOT NULL DEFAULT now()
);
