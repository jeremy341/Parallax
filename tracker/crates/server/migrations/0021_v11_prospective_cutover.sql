-- Keep the credit counted before V11 for every existing account.
-- NULL is reserved for accounts created after this migration.
ALTER TABLE users ADD COLUMN v11_effective_from DOUBLE PRECISION;
UPDATE users SET v11_effective_from = date_part('epoch', statement_timestamp());
