-- Programs plug in by API: each is an OAuth app, a set of keys and a review workspace with its own members. A program
-- sends submissions, its members decide. Nothing here changes counted time or trust. See docs/review.md.
-- Programs that existed before this were made by staff.
ALTER TABLE programs ADD COLUMN verified BOOLEAN NOT NULL DEFAULT FALSE;
UPDATE programs SET verified = TRUE;
ALTER TABLE programs ADD COLUMN client_secret_hash TEXT;
ALTER TABLE programs ADD COLUMN about TEXT NOT NULL DEFAULT '' CHECK (char_length(about) <= 1000);
ALTER TABLE programs ADD COLUMN second_look BOOLEAN NOT NULL DEFAULT TRUE;
ALTER TABLE programs ADD COLUMN second_look_hours INT NOT NULL DEFAULT 40 CHECK (second_look_hours BETWEEN 0 AND 10000);
ALTER TABLE programs ADD COLUMN second_look_one_in INT NOT NULL DEFAULT 10 CHECK (second_look_one_in BETWEEN 0 AND 1000);
ALTER TABLE programs ADD COLUMN appeal_days INT NOT NULL DEFAULT 30 CHECK (appeal_days BETWEEN 0 AND 365);
ALTER TABLE programs ADD COLUMN checks_off TEXT[] NOT NULL DEFAULT '{}';
-- Saved replies: [{"name","text"}].
ALTER TABLE programs ADD COLUMN replies JSONB NOT NULL DEFAULT '[]';
-- The questions a lead added to the review form: [{"id","label","help","kind","options","required","archived"}].
ALTER TABLE programs ADD COLUMN fields JSONB NOT NULL DEFAULT '[]';
-- Empty guidelines gate nobody. A member whose `guidelines_read` is behind the version has to read them first.
ALTER TABLE programs ADD COLUMN guidelines TEXT NOT NULL DEFAULT '' CHECK (char_length(guidelines) <= 20000);
ALTER TABLE programs ADD COLUMN guidelines_version INT NOT NULL DEFAULT 0;

CREATE TABLE program_members (
    program_id BIGINT NOT NULL REFERENCES programs ON DELETE CASCADE,
    user_id BIGINT NOT NULL REFERENCES users ON DELETE CASCADE,
    role TEXT NOT NULL CHECK (role IN ('lead', 'reviewer', 'fraud')),
    markers TEXT[] NOT NULL DEFAULT '{}' CHECK (markers <@ ARRAY['final', 'no_review']),
    guidelines_read INT NOT NULL DEFAULT 0,
    -- The member's own saved replies, which only they see: [{"name","text"}].
    replies JSONB NOT NULL DEFAULT '[]',
    added_by BIGINT REFERENCES users ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (program_id, user_id)
);
CREATE INDEX program_members_user ON program_members (user_id);

CREATE TABLE program_invites (
    id BIGSERIAL PRIMARY KEY,
    program_id BIGINT NOT NULL REFERENCES programs ON DELETE CASCADE,
    code_hash TEXT NOT NULL UNIQUE,
    role TEXT NOT NULL CHECK (role IN ('lead', 'reviewer', 'fraud')),
    created_by BIGINT REFERENCES users ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at TIMESTAMPTZ NOT NULL,
    used_at TIMESTAMPTZ,
    used_by BIGINT REFERENCES users ON DELETE SET NULL
);
CREATE INDEX program_invites_program ON program_invites (program_id);

-- Connecting again leaves the old token working until the new code is traded, so only rows with a token are one a
-- person and program. Unfinished codes may be several.
DROP INDEX app_grants_one_live;
CREATE UNIQUE INDEX app_grants_one_token ON app_grants (user_id, program_id) WHERE revoked_at IS NULL AND token_hash IS NOT NULL;
CREATE INDEX app_grants_person ON app_grants (user_id, program_id) WHERE revoked_at IS NULL;

-- What a connection allowed. Connections made before scopes read hours. A client with a secret needs no PKCE.
ALTER TABLE app_grants ADD COLUMN scopes TEXT[] NOT NULL DEFAULT '{read}';
ALTER TABLE app_grants ALTER COLUMN code_challenge DROP NOT NULL;

CREATE TABLE submissions (
    id BIGSERIAL PRIMARY KEY,
    user_id BIGINT NOT NULL REFERENCES users ON DELETE CASCADE,
    program_id BIGINT NOT NULL REFERENCES programs ON DELETE CASCADE,
    -- The program's own id for it, and a hash of what it sent, which tells a repeat from a change.
    external_id TEXT NOT NULL CHECK (char_length(external_id) BETWEEN 1 AND 100),
    content_hash TEXT NOT NULL,
    -- Whether the program's webhooks were told that the participant removed it while this waited.
    told_closed BOOLEAN NOT NULL DEFAULT FALSE,
    status TEXT NOT NULL DEFAULT 'waiting'
        CHECK (status IN ('waiting', 'second_look', 'ban_proposed', 'approved', 'rejected', 'changes', 'withdrawn')),
    -- While `held_at` is set nothing is decided, confirmed or claimed.
    held_by BIGINT REFERENCES users ON DELETE SET NULL,
    held_at TIMESTAMPTZ,
    held_reason TEXT CHECK (char_length(held_reason) BETWEEN 1 AND 2000),
    title TEXT NOT NULL CHECK (char_length(title) BETWEEN 1 AND 120),
    description TEXT NOT NULL CHECK (char_length(description) BETWEEN 1 AND 4000),
    repo_url TEXT NOT NULL CHECK (char_length(repo_url) <= 500),
    repo_key TEXT NOT NULL,
    demo_url TEXT NOT NULL CHECK (char_length(demo_url) <= 500),
    projects TEXT[] NOT NULL CHECK (cardinality(projects) BETWEEN 1 AND 20),
    tz TEXT NOT NULL,
    from_day DATE NOT NULL,
    to_day DATE NOT NULL CHECK (to_day >= from_day),
    start_ts DOUBLE PRECISION NOT NULL,
    end_ts DOUBLE PRECISION NOT NULL,
    claimed_secs BIGINT NOT NULL CHECK (claimed_secs >= 60),
    -- The figures frozen when this round was sent. `stretches` is the counted time this submission holds.
    counted_secs BIGINT NOT NULL,
    agent_secs BIGINT NOT NULL,
    input_secs BIGINT NOT NULL DEFAULT 0,
    stretches JSONB NOT NULL,
    checks JSONB NOT NULL DEFAULT '[]',
    clear JSONB NOT NULL DEFAULT '[]',
    checked_at TIMESTAMPTZ,
    github JSONB NOT NULL DEFAULT '{}',
    github_state TEXT NOT NULL CHECK (github_state IN ('waiting', 'done', 'off', 'failed')),
    github_tries INT NOT NULL DEFAULT 0,
    github_next TIMESTAMPTZ NOT NULL DEFAULT now(),
    round INT NOT NULL DEFAULT 1,
    version INT NOT NULL DEFAULT 1,
    approved_secs BIGINT,
    claimed_by BIGINT REFERENCES users ON DELETE SET NULL,
    claim_until TIMESTAMPTZ,
    submitted_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (program_id, external_id)
);
CREATE INDEX submissions_user ON submissions (user_id, id DESC);
CREATE INDEX submissions_queue ON submissions (program_id, status, submitted_at);
CREATE INDEX submissions_repo ON submissions (program_id, repo_key);
CREATE INDEX submissions_github ON submissions (github_next) WHERE github_state = 'waiting';
-- For the frequent look for participants who removed their program.
CREATE INDEX submissions_untold ON submissions (id) WHERE NOT told_closed AND status IN ('waiting', 'second_look', 'ban_proposed');
CREATE INDEX submissions_told ON submissions (id) WHERE told_closed;

-- Append-only: the app never edits or deletes an event.
CREATE TABLE submission_events (
    id BIGSERIAL PRIMARY KEY,
    submission_id BIGINT NOT NULL REFERENCES submissions ON DELETE CASCADE,
    at TIMESTAMPTZ NOT NULL DEFAULT now(),
    actor_id BIGINT REFERENCES users ON DELETE SET NULL,
    by_role TEXT NOT NULL CHECK (by_role IN ('program', 'reviewer', 'server')),
    text TEXT NOT NULL,
    detail TEXT
);
CREATE INDEX submission_events_submission ON submission_events (submission_id, id);

CREATE TABLE submission_decisions (
    id BIGSERIAL PRIMARY KEY,
    submission_id BIGINT NOT NULL REFERENCES submissions ON DELETE CASCADE,
    round INT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('decision', 'appeal')),
    state TEXT NOT NULL CHECK (state IN ('held', 'final', 'returned', 'reopened', 'dropped')),
    -- `ban` is a proposed ban; outside the team it reads as `rejected`.
    outcome TEXT NOT NULL CHECK (outcome IN ('approved', 'changes', 'rejected', 'ban')),
    -- How long a proposed ban is to last; NULL has no end.
    ban_days INT CHECK (ban_days BETWEEN 1 AND 9999),
    -- [{"id","label","value"}], the labels as they read then.
    answers JSONB NOT NULL DEFAULT '[]',
    -- {"repo","demo","secs"}: what the reviewer opened from the desk and how long the submission was in front of them.
    opened JSONB,
    approved_secs BIGINT,
    reasons TEXT[] NOT NULL,
    cuts JSONB NOT NULL,
    checks JSONB NOT NULL,
    -- The counted stretches and every check result the decision was made on.
    based_on JSONB NOT NULL,
    message TEXT NOT NULL CHECK (char_length(message) <= 4000),
    note TEXT NOT NULL CHECK (char_length(note) <= 2000),
    decided_by BIGINT REFERENCES users ON DELETE SET NULL,
    decided_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    confirmed_by BIGINT REFERENCES users ON DELETE SET NULL,
    confirmed_at TIMESTAMPTZ
);
CREATE INDEX submission_decisions_submission ON submission_decisions (submission_id, id DESC);

CREATE TABLE submission_appeals (
    id BIGSERIAL PRIMARY KEY,
    submission_id BIGINT NOT NULL REFERENCES submissions ON DELETE CASCADE,
    decision_id BIGINT NOT NULL UNIQUE REFERENCES submission_decisions ON DELETE CASCADE,
    body TEXT NOT NULL CHECK (char_length(body) BETWEEN 1 AND 2000),
    at TIMESTAMPTZ NOT NULL DEFAULT now(),
    answered_at TIMESTAMPTZ
);
CREATE UNIQUE INDEX submission_appeals_open ON submission_appeals (submission_id) WHERE answered_at IS NULL;

-- Append-only, seen by reviewers only.
CREATE TABLE submission_notes (
    id BIGSERIAL PRIMARY KEY,
    submission_id BIGINT NOT NULL REFERENCES submissions ON DELETE CASCADE,
    author_id BIGINT REFERENCES users ON DELETE SET NULL,
    body TEXT NOT NULL CHECK (char_length(body) BETWEEN 1 AND 2000),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX submission_notes_submission ON submission_notes (submission_id, id);

-- A request for a fraud review and the scores people gave, newest last. No code writes a score of its own.
CREATE TABLE submission_fraud (
    id BIGSERIAL PRIMARY KEY,
    submission_id BIGINT NOT NULL REFERENCES submissions ON DELETE CASCADE,
    round INT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('ask', 'score')),
    score INT CHECK (score BETWEEN 0 AND 100),
    note TEXT NOT NULL CHECK (char_length(note) <= 2000),
    by_id BIGINT REFERENCES users ON DELETE SET NULL,
    at TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- Set on a request when its submission is reopened. One of an earlier round is closed by the round.
    closed BOOLEAN NOT NULL DEFAULT FALSE,
    CHECK ((kind = 'score') = (score IS NOT NULL))
);
CREATE INDEX submission_fraud_submission ON submission_fraud (submission_id, id);

-- A ban from one program only. It never touches the account, the connection or another program.
CREATE TABLE program_bans (
    id BIGSERIAL PRIMARY KEY,
    program_id BIGINT NOT NULL REFERENCES programs ON DELETE CASCADE,
    user_id BIGINT NOT NULL REFERENCES users ON DELETE CASCADE,
    submission_id BIGINT REFERENCES submissions ON DELETE SET NULL,
    message TEXT NOT NULL CHECK (char_length(message) <= 4000),
    note TEXT NOT NULL CHECK (char_length(note) <= 2000),
    proposed_by BIGINT REFERENCES users ON DELETE SET NULL,
    confirmed_by BIGINT REFERENCES users ON DELETE SET NULL,
    at TIMESTAMPTZ NOT NULL DEFAULT now(),
    until TIMESTAMPTZ,
    lifted_at TIMESTAMPTZ,
    lifted_by BIGINT REFERENCES users ON DELETE SET NULL,
    lifted_reason TEXT CHECK (char_length(lifted_reason) <= 2000)
);
-- One ban a person and program that was not lifted; one that ran out is marked lifted before the next.
CREATE UNIQUE INDEX program_bans_live ON program_bans (program_id, user_id) WHERE lifted_at IS NULL;
CREATE INDEX program_bans_program ON program_bans (program_id, id);

-- What was changed in a program and by whom. Append-only; never a secret, an invite code or a private reply.
CREATE TABLE program_events (
    id BIGSERIAL PRIMARY KEY,
    program_id BIGINT NOT NULL REFERENCES programs ON DELETE CASCADE,
    at TIMESTAMPTZ NOT NULL DEFAULT now(),
    actor_id BIGINT REFERENCES users ON DELETE SET NULL,
    -- Whose submission or ban the line is about. A lead does not read those about themself.
    subject_id BIGINT REFERENCES users ON DELETE SET NULL,
    text TEXT NOT NULL,
    detail TEXT
);
CREATE INDEX program_events_program ON program_events (program_id, id DESC);

-- A program's own answer to a picture request. Another program never sees it, or that there is one.
CREATE TABLE proof_answers (
    request_id BIGINT NOT NULL REFERENCES proof_requests ON DELETE CASCADE,
    program_id BIGINT NOT NULL REFERENCES programs ON DELETE CASCADE,
    decision TEXT NOT NULL CHECK (decision IN ('ok', 'not_ok')),
    note TEXT NOT NULL CHECK (char_length(note) <= 2000),
    answered_by BIGINT REFERENCES users ON DELETE SET NULL,
    answered_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (request_id, program_id)
);

-- A program's webhooks use the same table and delivery engine as a person's. Each row belongs to exactly one of the two,
-- and takes only its own kind of event. Only a program's address may be a local one, for trying things out.
ALTER TABLE webhook_endpoints ALTER COLUMN user_id DROP NOT NULL;
ALTER TABLE webhook_endpoints ADD COLUMN program_id BIGINT REFERENCES programs ON DELETE CASCADE;
ALTER TABLE webhook_endpoints ADD CONSTRAINT webhook_endpoints_owner CHECK ((user_id IS NULL) <> (program_id IS NULL));
ALTER TABLE webhook_endpoints DROP CONSTRAINT webhook_endpoints_url_check;
ALTER TABLE webhook_endpoints ADD CONSTRAINT webhook_endpoints_url_check
    CHECK (char_length(url) BETWEEN 8 AND 2048 AND (url LIKE 'https://%' OR program_id IS NOT NULL));
ALTER TABLE webhook_endpoints DROP CONSTRAINT webhook_endpoints_events_check;
ALTER TABLE webhook_endpoints ADD CONSTRAINT webhook_endpoints_events_check
    CHECK (cardinality(events) BETWEEN 1 AND 3 AND CASE WHEN program_id IS NULL
        THEN events <@ ARRAY['device.connected', 'device.retired', 'day.summary']::text[]
        ELSE events <@ ARRAY['submission.decided', 'submission.reopened', 'submission.closed']::text[] END);
CREATE INDEX webhook_endpoints_program ON webhook_endpoints (program_id) WHERE program_id IS NOT NULL;
ALTER TABLE webhook_deliveries DROP CONSTRAINT webhook_deliveries_event_check;
ALTER TABLE webhook_deliveries ADD CONSTRAINT webhook_deliveries_event_check
    CHECK (event IN ('device.connected', 'device.retired', 'day.summary', 'submission.decided', 'submission.reopened',
        'submission.closed', 'webhook.test'));
ALTER TABLE webhook_deliveries ADD COLUMN submission_id BIGINT REFERENCES submissions ON DELETE CASCADE;

ALTER TABLE proof_requests DROP CONSTRAINT proof_requests_reason_check;
ALTER TABLE proof_requests ADD CONSTRAINT proof_requests_reason_check
    CHECK (reason IN ('unbroken_input', 'dense_input', 'regular_input', 'overlap', 'no_output', 'random'));

-- For the two checks that look across accounts.
--
-- Each build reads its whole table and blocks writes to it until the migration commits. On a large database, build them
-- beforehand as 0023 describes, with the same names and definitions and CREATE INDEX CONCURRENTLY (docs/review.md has
-- the statements); these then do nothing.
CREATE INDEX IF NOT EXISTS spans_twins ON spans (start_ts, end_ts) WHERE end_ts - start_ts >= 30;
CREATE INDEX IF NOT EXISTS commits_sha ON commits (sha);
