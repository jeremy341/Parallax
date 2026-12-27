-- Submissions: a participant hands a project and part of its counted time to a program, and people decide. Nothing
-- here changes counted time or trust. 0027 is taken by app grants, which may land before or after this one.
ALTER TABLE programs ADD COLUMN open BOOLEAN NOT NULL DEFAULT FALSE;
ALTER TABLE programs ADD COLUMN second_look BOOLEAN NOT NULL DEFAULT TRUE;
ALTER TABLE programs ADD COLUMN about TEXT NOT NULL DEFAULT '' CHECK (char_length(about) <= 1000);

CREATE TABLE program_reviewers (
    program_id BIGINT NOT NULL REFERENCES programs ON DELETE CASCADE,
    user_id BIGINT NOT NULL REFERENCES users ON DELETE CASCADE,
    added_by BIGINT REFERENCES users ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (program_id, user_id)
);
CREATE INDEX program_reviewers_user ON program_reviewers (user_id);

CREATE TABLE submissions (
    id BIGSERIAL PRIMARY KEY,
    user_id BIGINT NOT NULL REFERENCES users ON DELETE CASCADE,
    program_id BIGINT NOT NULL REFERENCES programs ON DELETE CASCADE,
    status TEXT NOT NULL DEFAULT 'waiting'
        CHECK (status IN ('waiting', 'second_look', 'approved', 'rejected', 'changes', 'withdrawn')),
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
    submitted_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX submissions_user ON submissions (user_id, id DESC);
CREATE INDEX submissions_queue ON submissions (program_id, status, submitted_at);
CREATE INDEX submissions_repo ON submissions (repo_key);
CREATE INDEX submissions_github ON submissions (github_next) WHERE github_state = 'waiting';

-- Append-only: the app never edits or deletes an event. `mine` is what the participant reads, or NULL if not theirs.
CREATE TABLE submission_events (
    id BIGSERIAL PRIMARY KEY,
    submission_id BIGINT NOT NULL REFERENCES submissions ON DELETE CASCADE,
    at TIMESTAMPTZ NOT NULL DEFAULT now(),
    actor_id BIGINT REFERENCES users ON DELETE SET NULL,
    by_role TEXT NOT NULL CHECK (by_role IN ('participant', 'reviewer', 'server')),
    text TEXT NOT NULL,
    mine TEXT,
    detail TEXT
);
CREATE INDEX submission_events_submission ON submission_events (submission_id, id);

CREATE TABLE submission_decisions (
    id BIGSERIAL PRIMARY KEY,
    submission_id BIGINT NOT NULL REFERENCES submissions ON DELETE CASCADE,
    round INT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('decision', 'appeal')),
    state TEXT NOT NULL CHECK (state IN ('held', 'final', 'returned', 'reopened', 'dropped')),
    outcome TEXT NOT NULL CHECK (outcome IN ('approved', 'changes', 'rejected')),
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
