# Programs: what Parallax does and does not do

A program runs its own site, form and review tool. Parallax is where the data comes from: the person allows the
program, ticks projects and dates, and the program reads their time, timeline, checks, pictures and signed claims
([program-api.md](program-api.md), proposed, to be agreed). Parallax makes no decision about their work and is not told
one. The developer guide is `site/src/content/docs/docs/programs.md`.

A program's lead manages keys, return addresses, the client secret and the submit link at `/app/programs/`.

## Submit link

`/submit/{program}` is off until a lead saves a form address. It signs the person in, asks for projects and dates, adds
them to what that program may read (the same as ticking them on the consent page, with the `review` scope only), freezes
a claim and sends them to the form. Placeholders: `{hours}`, `{claim_id}`, `{user_id}`, `{username}`, `{project}`,
`{from}`, `{to}`. A person can edit a filled form, so the program fetches the claim by id. The claim's `external_ref`
begins with `link-` and holds a hash of the projects, dates and counted stretches, so the same record gives the same
claim. A program's own `external_ref` may not begin with `link-`.

## The review desk that was here

Parallax had a review desk: submissions, decisions, second looks, holds, appeals, program bans, reviewer notes, team
roles, result pages and decision webhooks. All of it is gone from the code, and `/review` answers with a page saying
where things went. **No table or column is dropped and nothing is deleted.** The data export still holds a person's
submissions, decisions, bans and claims, and `/api/app/claims/{submission}` still serves their old claims.

## Upgrading

**The live desk stays until the owner deploys this version.** Before that:

1. Tell every program using the desk. Waiting submissions, appeals and holds stop being reachable, so decide them first.
2. Tell them what replaces it: the program API, and the new submit link names. `{review_url}`, `{submission_id}`,
   `{title}`, `{description}`, `{repo_url}` and `{demo_url}` are no longer filled in, so a lead saves the form again.
3. Program bans stop applying: a program that wants one keeps its own list.

Program webhooks stop: anything still queued for one stays in the database and is not sent.

After deploying, stop and remove the desk's service and `PARALLAX_REVIEW_APP`; the server ignores the setting.

Migration 0029 adds an index on `spans` and one on `commits`. Each build reads the whole table and blocks writes to it
until the migration commits, and the server serves nothing meanwhile. On a large database, build them beforehand,
outside a transaction, as for [0023](../crates/server/migrations/0023_upload_state_indexes.sql); the migration then
leaves them alone. Drop an index a failed concurrent build left invalid before retrying.

```sql
CREATE INDEX CONCURRENTLY IF NOT EXISTS spans_twins ON spans (start_ts, end_ts) WHERE end_ts - start_ts >= 30;
CREATE INDEX CONCURRENTLY IF NOT EXISTS commits_sha ON commits (sha);
```

## Rolling back

The server adds this with migration 0029, and an older server refuses to start on a database that has it. To go back
without restoring a backup, stop the server and run this before the lines for older migrations. It deletes every
submission, membership and program webhook, and ends the connections an older server would read wrongly.

```sql
BEGIN;
DELETE FROM webhook_endpoints WHERE program_id IS NOT NULL;
ALTER TABLE webhook_deliveries DROP COLUMN submission_id;
ALTER TABLE webhook_deliveries DROP CONSTRAINT webhook_deliveries_event_check;
ALTER TABLE webhook_deliveries ADD CONSTRAINT webhook_deliveries_event_check
    CHECK (event IN ('device.connected', 'device.retired', 'day.summary', 'webhook.test'));
ALTER TABLE webhook_endpoints DROP COLUMN program_id;
ALTER TABLE webhook_endpoints ALTER COLUMN user_id SET NOT NULL;
ALTER TABLE webhook_endpoints ADD CONSTRAINT webhook_endpoints_url_check
    CHECK (char_length(url) BETWEEN 8 AND 2048 AND url LIKE 'https://%');
ALTER TABLE webhook_endpoints ADD CONSTRAINT webhook_endpoints_events_check
    CHECK (cardinality(events) BETWEEN 1 AND 3
        AND events <@ ARRAY['device.connected', 'device.retired', 'day.summary']::text[]);

DROP TABLE proof_answers, submission_notes, submission_fraud, submission_appeals, submission_decisions, submission_events,
    program_bans, program_events, submissions, program_invites, program_members;
ALTER TABLE programs DROP COLUMN verified, DROP COLUMN client_secret_hash, DROP COLUMN about, DROP COLUMN second_look,
    DROP COLUMN second_look_hours, DROP COLUMN second_look_one_in, DROP COLUMN appeal_days, DROP COLUMN checks_off,
    DROP COLUMN replies, DROP COLUMN fields, DROP COLUMN guidelines, DROP COLUMN guidelines_version;

UPDATE app_grants SET revoked_at = now() WHERE revoked_at IS NULL AND (token_hash IS NULL OR NOT 'read' = ANY(scopes));
UPDATE app_grants SET code_challenge = '' WHERE code_challenge IS NULL;
ALTER TABLE app_grants ALTER COLUMN code_challenge SET NOT NULL;
ALTER TABLE app_grants DROP COLUMN scopes;
DROP INDEX app_grants_one_token, app_grants_person;
CREATE UNIQUE INDEX app_grants_one_live ON app_grants (user_id, program_id) WHERE revoked_at IS NULL;

DROP INDEX spans_twins, commits_sha;
DELETE FROM proof_requests WHERE reason = 'regular_input';
ALTER TABLE proof_requests DROP CONSTRAINT proof_requests_reason_check;
ALTER TABLE proof_requests ADD CONSTRAINT proof_requests_reason_check
    CHECK (reason IN ('unbroken_input', 'dense_input', 'overlap', 'no_output', 'random'));
DELETE FROM schema_migrations WHERE version = 29;
COMMIT;
```
