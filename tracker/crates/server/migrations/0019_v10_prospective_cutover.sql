-- Retain the published credit that predates V10 for every existing account.
-- The boundary is shared across its devices and survives restarts/rebuilds.
ALTER TABLE users ADD COLUMN v10_effective_from DOUBLE PRECISION;
UPDATE users SET v10_effective_from = date_part('epoch', statement_timestamp());
