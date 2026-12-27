-- Connected apps: staff give a program the addresses it may send people back to, and a person lets it read their hours.
ALTER TABLE programs ADD COLUMN redirect_uris TEXT[] NOT NULL DEFAULT '{}';

-- One row per time a person pressed Authorize. Codes and tokens are stored hashed.
CREATE TABLE app_grants (
    id BIGSERIAL PRIMARY KEY,
    user_id BIGINT NOT NULL REFERENCES users ON DELETE CASCADE,
    program_id BIGINT NOT NULL REFERENCES programs ON DELETE CASCADE,
    redirect_uri TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at TIMESTAMPTZ NOT NULL,
    code_hash TEXT NOT NULL UNIQUE,
    code_challenge TEXT NOT NULL,
    code_expires_at TIMESTAMPTZ NOT NULL,
    token_hash TEXT UNIQUE,
    last_read_at TIMESTAMPTZ,
    revoked_at TIMESTAMPTZ
);
CREATE UNIQUE INDEX app_grants_one_live ON app_grants (user_id, program_id) WHERE revoked_at IS NULL;
CREATE INDEX app_grants_program ON app_grants (program_id) WHERE revoked_at IS NULL;
