# Deploying and rolling back the V11 server (migrations 0021 and 0022)

Rehearsed on 24 December 2026 with synthetic accounts: the server of `main` (`ae5c811`, schema 20) and of this branch
(`29b4cb6`, schema 22), both debug builds on Windows, against a throwaway PostgreSQL 17 with `fsync` off. Nothing here
was run on Nest. The commands under "Deploy" and "Roll back" are written from `deploy/nest/`; only their SQL, the dump
and the restore were rehearsed.

## What changes in the database

- **0021** adds `users.v11_effective_from` and sets it to the time of the migration for every existing account.
- **0022** adds a hidden project row for each project only an editor reported, for accounts that hide new projects.
  Until it runs, those project names are public.

The server applies both when it starts, each in its own transaction, then recounts every account in the background.

## Know before you deploy

- **The deploy helper cannot undo this deploy.** If a health check fails after the migrations, it puts the old binary
  back, and that binary refuses to start: `the database has migration 22 but this build only knows up to 20`. The site
  is then down. The helper does nothing while the service is inactive, so merging a fix does not bring it back either.
- **The timer deploys `main` by itself.** While `parallax-deploy.timer` is on, merging this branch starts the migration
  within minutes, with no backup. It also deploys again after a manual rollback.
- **Work that has not uploaded yet is never counted.** An existing account's activity from before the migration is
  stored if it arrives later, but adds no time. In the rehearsal a laptop that had been offline lost 50 minutes and a
  device whose upload the old server refused (it contained "tracking off") lost 40. Ask people to sync first, and expect
  devices stuck on `bad_pause_until` to lose their backlog.
- **The desktop release is separate.** Released 0.1.21 clients still count with V10 locally while the site shows V11.
  This branch still carries version 0.1.21, so it needs a new version before clients can update.

## Deploy

1. Before merging: `systemctl disable --now parallax-deploy.timer`.
2. Merge, and wait for the `nest-build.yml` run of that commit.
3. Back up as root. The file holds personal data: keep it readable by root only, and delete it once the deploy is settled.

   ```sh
   (umask 077; runuser -u postgres -- pg_dump -Fc parallax > /root/parallax-before-0021.dump)
   pg_restore --list /root/parallax-before-0021.dump | head
   readlink -f /srv/parallax/parallax-server   # the old binary, needed for a rollback
   ```

4. `systemctl start parallax-deploy.service`, then read `journalctl -u parallax-deploy.service -n 30` and
   `journalctl -u parallax.service -n 50`. Expect `applied migration` for 21 and 22, then `rebuilt stored credit`.
5. Check that day totals from before today are unchanged, and that a signed-out visitor sees no project of an account
   that hides them.
6. Enable the timer again only when no rollback is planned.

With two million editor heartbeats the new server was healthy after 3 seconds. The helper gives up after about 24.

## Roll back

Keep the timer off. Try A first. Use B only if the data itself is wrong.

### A. Keep the data, go back to schema 20

```sh
systemctl stop parallax.service
runuser -u postgres -- psql -d parallax -v ON_ERROR_STOP=1 <<'SQL'
BEGIN;
ALTER TABLE users DROP COLUMN v11_effective_from;
DELETE FROM schema_migrations WHERE version IN (21, 22);
UPDATE users SET credit_revision = 0;
COMMIT;
SQL
ln -sfn /srv/parallax/deploy/<old commit>/parallax-server /srv/parallax/parallax-server
systemctl start parallax.service
```

- No event is lost. The old server recounts each account from its V10 start, so time V11 counted becomes V10 time and
  late uploads count again.
- Do not skip `DROP COLUMN`: the old server starts without it, but the next upgrade then fails with
  `column "v11_effective_from" of relation "users" already exists`.
- Do not skip `credit_revision`: the old server only recounts accounts below its own revision (15), and the new one left
  them at 16.
- Rows hidden by 0022 stay hidden. Projects only an editor reports from now on are public again under the old server.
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
