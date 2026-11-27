-- Labels and repository links are explicit owner settings, never imported from
-- a device's opaque project identity. Existing visibility is preserved.
ALTER TABLE projects ADD COLUMN display_name TEXT
    CHECK (display_name IS NULL OR (char_length(display_name) BETWEEN 1 AND 80 AND display_name !~ '[[:cntrl:]]'));
-- Old releases inferred repository links from raw project IDs. A stored legacy
-- URL is not evidence of explicit owner consent to include it in a packet.
ALTER TABLE projects ADD COLUMN metadata_saved_at TIMESTAMPTZ;
