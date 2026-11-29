-- Temporary metadata-only review flags. Never enter the credited spans ledger.
CREATE TABLE reading_review_gaps (
    device_id BIGINT NOT NULL REFERENCES devices ON DELETE CASCADE,
    user_id BIGINT NOT NULL REFERENCES users ON DELETE CASCADE,
    start_ts DOUBLE PRECISION NOT NULL,
    end_ts DOUBLE PRECISION NOT NULL,
    project TEXT NOT NULL,
    CHECK (end_ts > start_ts AND end_ts - start_ts <= 21600)
);
CREATE INDEX reading_review_gaps_device_start ON reading_review_gaps (device_id, start_ts);
CREATE INDEX reading_review_gaps_user_start ON reading_review_gaps (user_id, start_ts);
