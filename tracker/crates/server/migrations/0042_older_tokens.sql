-- Signing in again gives a new token and the earlier ones keep working, as with Hackatime: the new grant carries their
-- hashes, so whatever ends the grant ends all of them.
ALTER TABLE app_grants ADD COLUMN older_token_hashes TEXT[] NOT NULL DEFAULT '{}';
CREATE INDEX app_grants_older_tokens ON app_grants USING GIN (older_token_hashes) WHERE revoked_at IS NULL;
