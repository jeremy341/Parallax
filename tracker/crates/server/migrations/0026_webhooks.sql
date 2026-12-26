-- Signed webhooks for account events. The signing secret is stored because every delivery is signed with it, so it can't be
-- hashed. It is returned once, at creation, and never shown again or written to the audit log.
CREATE TABLE webhook_endpoints (
    id BIGSERIAL PRIMARY KEY,
    user_id BIGINT NOT NULL REFERENCES users ON DELETE CASCADE,
    url TEXT NOT NULL CHECK (char_length(url) BETWEEN 8 AND 2048 AND url LIKE 'https://%'),
    host TEXT NOT NULL CHECK (char_length(host) BETWEEN 1 AND 253),
    events TEXT[] NOT NULL CHECK (cardinality(events) BETWEEN 1 AND 3
        AND events <@ ARRAY['device.connected', 'device.retired', 'day.summary']::text[]),
    secret TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- The last local day whose day.summary was queued, so each day is sent once.
    last_summary_day DATE,
    failure_streak INT NOT NULL DEFAULT 0 CHECK (failure_streak >= 0),
    last_status INT,
    last_attempt_at TIMESTAMPTZ,
    disabled_at TIMESTAMPTZ,
    disabled_reason TEXT
);
CREATE INDEX webhook_endpoints_user ON webhook_endpoints (user_id);

-- One row per event and endpoint, written in the transaction that caused the event. A delivery that is still pending
-- is claimed with a lease, so several servers can share the table.
CREATE TABLE webhook_deliveries (
    id BIGSERIAL PRIMARY KEY,
    endpoint_id BIGINT NOT NULL REFERENCES webhook_endpoints ON DELETE CASCADE,
    event TEXT NOT NULL CHECK (event IN ('device.connected', 'device.retired', 'day.summary', 'webhook.test')),
    payload JSONB NOT NULL,
    state TEXT NOT NULL DEFAULT 'pending' CHECK (state IN ('pending', 'sent', 'failed', 'dropped')),
    attempts INT NOT NULL DEFAULT 0,
    next_attempt_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    leased_until TIMESTAMPTZ,
    last_status INT,
    last_error TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    finished_at TIMESTAMPTZ
);
CREATE INDEX webhook_deliveries_due ON webhook_deliveries (next_attempt_at) WHERE state = 'pending';
CREATE INDEX webhook_deliveries_endpoint_pending ON webhook_deliveries (endpoint_id) WHERE state = 'pending';
CREATE INDEX webhook_deliveries_finished ON webhook_deliveries (finished_at) WHERE finished_at IS NOT NULL;
