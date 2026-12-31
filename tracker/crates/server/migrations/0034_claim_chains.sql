-- The chain records a claim's `chains_hash` commits to. Kept beside the signed text, so a program can be given the
-- claim without them.
ALTER TABLE claims ADD COLUMN chains TEXT;
