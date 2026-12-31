-- Receipts the server has issued: a sealed one counts only if it is listed here for that device.
CREATE TABLE receipts (
    device_id BIGINT NOT NULL REFERENCES devices ON DELETE CASCADE,
    nonce TEXT NOT NULL,
    events BIGINT NOT NULL,
    head TEXT NOT NULL,
    at_ms BIGINT NOT NULL,
    key_id TEXT NOT NULL,
    sig TEXT NOT NULL,
    PRIMARY KEY (device_id, nonce)
);
CREATE INDEX receipts_latest ON receipts (device_id, events DESC);

-- When each run of a chain was written: after the receipt sealed before it (none: unknown), and before it got here.
CREATE TABLE chain_stretches (
    device_id BIGINT NOT NULL REFERENCES devices ON DELETE CASCADE,
    first_seq BIGINT NOT NULL,
    last_seq BIGINT NOT NULL,
    not_before DOUBLE PRECISION,
    not_after DOUBLE PRECISION NOT NULL,
    PRIMARY KEY (device_id, first_seq)
);

ALTER TABLE devices ADD COLUMN sealed_at DOUBLE PRECISION;
