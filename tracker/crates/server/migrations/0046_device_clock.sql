-- How many seconds ahead of the server the computer's newest event was at its last upload, where that is enough to
-- matter. NULL otherwise. It is the one thing kept for "is my time being counted?".
ALTER TABLE devices ADD COLUMN clock_ahead_s DOUBLE PRECISION;
