-- New projects start hidden when the account preference is enabled.
ALTER TABLE users ADD COLUMN hide_projects BOOLEAN NOT NULL DEFAULT FALSE;
