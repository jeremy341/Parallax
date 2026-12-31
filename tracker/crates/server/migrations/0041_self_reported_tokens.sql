-- Set by the server when a row's tool is not one Parallax reads itself, and kept: a tool that gets a reader later does
-- not lose the mark on what was already sent.
ALTER TABLE token_hours ADD COLUMN self_reported BOOLEAN NOT NULL DEFAULT FALSE;
