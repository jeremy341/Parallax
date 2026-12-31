# Deploying and rolling back the server (migrations 0021 to 0026)

For the first deploy of V11 and everything merged after it, onto a server that is still on schema 20.

Rehearsed on 27 December 2026 on Windows: debug builds of `ae5c811` (schema 20) and `35f9449` (schema 26) against a
throwaway PostgreSQL 17, with two synthetic accounts and 400 editor heartbeats. That covered the upgrade, the old server
refusing the upgraded database, both rollbacks, a second upgrade and building the indexes ahead of time. Nothing was run
on Nest. The `systemctl`, `runuser` and launcher commands are written from `deploy/nest/`; only their SQL, the dump and
the restore were rehearsed.

## What changes in the database

| Migration | Change |
| --- | --- |
| 0021 | Adds `users.v11_effective_from`, set to the time of the migration for every existing account. |
| 0022 | Adds a hidden project row for each project only an editor reported, for accounts that hide new projects. Until it runs, those project names are public. |
| 0023 | Three indexes on `events`. |
| 0024 | Adds `upload_usage` for the daily upload limits, and project rows for the other accounts' editor-only projects. |
| 0025 | Adds `api_tokens`. |
| 0026 | Adds `webhook_endpoints` and `webhook_deliveries`. |

The server applies them when it starts, each in its own transaction, before it listens. It then recounts every account
in the background.

## Know before you deploy

- **The deploy helper cannot undo this deploy.** If a health check fails after the migrations, it puts the old binary
  back, and that binary refuses to start: `the database has migration 26 but this build only knows up to 20`. The site
  is then down. The helper does nothing while the service is inactive, so merging a fix does not bring it back either.
- **The timer deploys `main` by itself**, with no backup, and deploys again after a manual rollback. Keep
  `parallax-deploy.timer` off until no rollback is planned.
- **The helper gives up after about 24 seconds.** 0023 reads the whole `events` table three times and blocks uploads
  while it does. On a large table, build the indexes first (step 4).
- **Work that has not uploaded yet is never counted.** An existing account's activity from before the migration is
  stored if it arrives later, but adds no time. In a rehearsal on 24 December a laptop that had been offline lost
  50 minutes and a device whose upload the old server refused (it contained "tracking off") lost 40. Ask people to sync
  first, and expect devices stuck on `bad_pause_until` to lose their backlog.
- **Uploads get a daily limit** of 1,000,000 rows and 512 MiB per account. `PARALLAX_DAILY_UPLOAD_ROWS` and
  `PARALLAX_DAILY_UPLOAD_BYTES` in `/etc/parallax/server.env` change it.
- **The desktop release is separate.** Released 0.1.21 clients still count with V10 locally while the site shows V11.
  `main` still carries version 0.1.21, so it needs a new version before clients can update.

## Deploy

1. Check that the timer is off and the database is where this note starts. Disable the timer if it is not off, and stop
   here if the second command does not print `20`.

   ```sh
   systemctl is-enabled parallax-deploy.timer   # disabled
   runuser -u postgres -- psql -d parallax -Atc 'SELECT max(version) FROM schema_migrations'
   ```

2. Set `PARALLAX_TRUSTED_PROXY` in `/etc/parallax/server.env` if it is missing, as
   [the Nest notes](../deploy/nest/README.md#proxy-address-and-rate-limits) describe. Without it every visitor shares one
   rate limit.
3. Check that `nest-build.yml` passed on the current commit of `main`. That commit is what gets deployed. If it has a
   migration after 0026, stop and add it to this note first (see [0027](#if-main-also-has-0027) below).
4. Only if `events` is large (millions of rows), build the indexes while the old server is still running. 0023 then does
   nothing.

   ```sh
   runuser -u postgres -- psql -d parallax -v ON_ERROR_STOP=1 <<'SQL'
   CREATE INDEX CONCURRENTLY IF NOT EXISTS events_device_state ON events (device_id, ts, seq) WHERE kind IN ('start', 'backends', 'pause', 'resume');
   CREATE INDEX CONCURRENTLY IF NOT EXISTS events_device_focus ON events (device_id, ts, seq) WHERE kind = 'focus';
   CREATE INDEX CONCURRENTLY IF NOT EXISTS events_device_heartbeat ON events (device_id, ts, seq)
       WHERE kind = 'heartbeat' AND project IS NOT NULL AND COALESCE(body->>'path', '') <> '';
   SQL
   runuser -u postgres -- psql -d parallax -Atc 'SELECT indexrelid::regclass FROM pg_index WHERE NOT indisvalid'
   ```

   The last command must print nothing. Drop any index it lists and build it again, or the migration keeps the broken one.
5. Back up as root. The file holds personal data: keep it readable by root only, and delete it once the deploy is settled.

   ```sh
   (umask 077; runuser -u postgres -- pg_dump -Fc parallax > /root/parallax-before-0021.dump)
   pg_restore --list /root/parallax-before-0021.dump | head
   readlink -f /srv/parallax/parallax-server   # the old binary, needed for a rollback
   ```

6. `systemctl start parallax-deploy.service`, then read `journalctl -u parallax-deploy.service -n 30` and
   `journalctl -u parallax.service -n 50`. Expect `applied migration` for 21 to 26, then `rebuilt stored credit`.
7. Check that day totals from before today are unchanged, and that a signed-out visitor sees no project of an account
   that hides them.
8. Enable the timer again only when no rollback is planned.

## Roll back

Keep the timer off. Try A first. Use B only if the data itself is wrong.

### A. Keep the data, go back to schema 20

```sh
systemctl stop parallax.service
runuser -u postgres -- psql -d parallax -v ON_ERROR_STOP=1 <<'SQL'
BEGIN;
ALTER TABLE users DROP COLUMN v11_effective_from;
DROP TABLE webhook_deliveries, webhook_endpoints, api_tokens, upload_usage;
DELETE FROM schema_migrations WHERE version > 20;
UPDATE users SET credit_revision = 0;
COMMIT;
SQL
ln -sfn /srv/parallax/deploy/<old commit>/parallax-server /srv/parallax/parallax-server
systemctl start parallax.service
```

- No event is lost. The old server recounts each account from its V10 start, so time V11 counted becomes V10 time and
  late uploads count again.
- API tokens and webhooks made since the deploy are deleted.
- Do not skip `DROP COLUMN` or `DROP TABLE`: the old server starts without them, but the next upgrade then fails because
  they already exist.
- The indexes from 0023 stay. They do no harm, and the next upgrade keeps them.
- Do not skip `credit_revision`: the old server only recounts accounts below its own revision (15), and the new one left
  them at 16.
- Project rows added by 0022 and 0024 stay, hidden or not. Projects only an editor reports from now on are public again
  under the old server.
- Upgrading again works. V11 then starts at the new migration time.

### B. Restore the backup

```sh
systemctl stop parallax.service
runuser -u postgres -- psql -c 'ALTER DATABASE parallax RENAME TO parallax_failed'
runuser -u postgres -- createdb --owner parallax parallax
runuser -u postgres -- pg_restore --exit-on-error -d parallax < /root/parallax-before-0021.dump
ln -sfn /srv/parallax/deploy/<old commit>/parallax-server /srv/parallax/parallax-server
systemctl start parallax.service
```

- Everything the server stored after the backup is gone: accounts, settings, sign-ins, and editor heartbeats sent
  straight to the server.
- Tracker events come back. The server answers a device's next upload with the last event it has, and the device sends
  the rest again. A device paired after the backup must sign in again.
- `parallax_failed` holds personal data. Drop it when it is no longer needed.

## If `main` also has 0027

0027 (connected apps, [pull request #36](https://github.com/jeremy341/Parallax/pull/36)) adds `app_grants` and
`programs.redirect_uris`. In rollback A, run this inside the same transaction. People's app connections are deleted.

```sql
DROP TABLE app_grants;
ALTER TABLE programs DROP COLUMN redirect_uris;
```

These two lines were tried against the migration's SQL only, not with a server built from that pull request.

## If `main` also has 0028 and 0029

Proof requests and programs. Back up first, and follow [Upgrading](review.md#upgrading) and
[Rolling back](review.md#rolling-back) in the review notes. An older server refuses to start on a database that has them.
If the running server has the review desk, follow [Upgrading](review.md#upgrading) before deploying a version without it.

## After the deploy: the installers

The first-install scripts fail on a computer without OpenSSL 3 until the second signing key exists. Follow
[the installer signing key](INSTALLER-KEY.md): create the key, publish a release, and deploy again with the public key
filled in. If `parallax-release.timer` is on, install the current `promote_release.py` before that release.
