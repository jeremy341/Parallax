-- What stood behind each round of a submission when it was sent. Written once and never changed.
CREATE TABLE claims (
    submission_id BIGINT NOT NULL REFERENCES submissions ON DELETE CASCADE,
    round INT NOT NULL,
    body TEXT NOT NULL,
    hash TEXT NOT NULL,
    key_id TEXT,
    sig TEXT,
    made_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (submission_id, round)
);
