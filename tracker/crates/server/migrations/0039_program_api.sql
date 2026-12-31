-- The projects and dates a person ticked for a program on the consent page. A program's server reads nothing of theirs
-- outside these. A row dies with its connection: reads join the live grant.
CREATE TABLE grant_windows (
    id BIGSERIAL PRIMARY KEY,
    grant_id BIGINT NOT NULL REFERENCES app_grants ON DELETE CASCADE,
    projects TEXT[] NOT NULL CHECK (cardinality(projects) BETWEEN 1 AND 50),
    from_day DATE NOT NULL,
    to_day DATE NOT NULL CHECK (to_day >= from_day)
);
CREATE INDEX grant_windows_grant ON grant_windows (grant_id);

-- Which Send text the person saw. 0: one that did not say a program's server can fetch and keep the pictures.
ALTER TABLE proof_requests ADD COLUMN send_terms INT NOT NULL DEFAULT 0;

-- A claim is a submission's round, or one a program asked for about a person's projects and dates.
ALTER TABLE claims DROP CONSTRAINT claims_pkey;
ALTER TABLE claims ADD COLUMN id BIGSERIAL PRIMARY KEY;
ALTER TABLE claims ALTER COLUMN submission_id DROP NOT NULL, ALTER COLUMN round DROP NOT NULL;
ALTER TABLE claims ADD COLUMN program_id BIGINT REFERENCES programs ON DELETE CASCADE;
ALTER TABLE claims ADD COLUMN user_id BIGINT REFERENCES users ON DELETE CASCADE;
ALTER TABLE claims ADD COLUMN external_ref TEXT CHECK (char_length(external_ref) BETWEEN 1 AND 200);
ALTER TABLE claims ADD COLUMN request_hash TEXT;
ALTER TABLE claims ADD CONSTRAINT claims_of_a_round UNIQUE (submission_id, round);
ALTER TABLE claims ADD CONSTRAINT claims_of_a_ref UNIQUE (program_id, user_id, external_ref);
ALTER TABLE claims ADD CONSTRAINT claims_one_kind CHECK (
    (submission_id IS NOT NULL AND round IS NOT NULL AND external_ref IS NULL)
    OR (submission_id IS NULL AND program_id IS NOT NULL AND user_id IS NOT NULL AND external_ref IS NOT NULL
        AND request_hash IS NOT NULL));
