-- Which text about `review` the person approved on the consent page. 0: one from before, which opens none of their record
-- to a program. 1: the one that says all projects that aren't hidden, any dates, and the window kind totals
-- (docs/window-kinds.md).
ALTER TABLE app_grants ADD COLUMN review_terms INT NOT NULL DEFAULT 0;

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
