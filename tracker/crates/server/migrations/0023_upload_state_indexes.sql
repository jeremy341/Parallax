-- Each upload looks up the state its device was in before the events it recomputes: the latest focus, start, pause, resume
-- and editor heartbeat. That state can be arbitrarily old, so these lookups can't be bounded in time, and on
-- events_device_ts alone they read the device's whole history.
--
-- Each build reads the whole events table and blocks inserts into it until the migration commits. The server migrates before
-- it listens, so on a restart it serves nothing until all three are built, and a deploy whose health check gives up first
-- (about 24 s on Nest) rolls back. On a large database, build them beforehand, outside a transaction, with the same names and
-- definitions and CREATE INDEX CONCURRENTLY; this migration then does nothing. Drop an index a failed concurrent build left
-- invalid before retrying, or IF NOT EXISTS keeps it.
CREATE INDEX IF NOT EXISTS events_device_state ON events (device_id, ts, seq) WHERE kind IN ('start', 'backends', 'pause', 'resume');
CREATE INDEX IF NOT EXISTS events_device_focus ON events (device_id, ts, seq) WHERE kind = 'focus';
CREATE INDEX IF NOT EXISTS events_device_heartbeat ON events (device_id, ts, seq)
    WHERE kind = 'heartbeat' AND project IS NOT NULL AND COALESCE(body->>'path', '') <> '';
