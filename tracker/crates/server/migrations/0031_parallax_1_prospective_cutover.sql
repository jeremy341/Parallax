-- Keep the credit counted before parallax_1 for every existing account.
-- NULL is reserved for accounts created after this migration.
ALTER TABLE users ADD COLUMN p1_effective_from DOUBLE PRECISION;
UPDATE users SET p1_effective_from = date_part('epoch', statement_timestamp());
