-- One project shown to whoever has its address. There is none until the owner makes one, and deleting the row is what
-- turns the address off. The token is the address, so it is kept as it is, to be shown again.
CREATE TABLE project_shares (
    token TEXT PRIMARY KEY,
    user_id BIGINT NOT NULL REFERENCES users ON DELETE CASCADE,
    project TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (user_id, project)
);

-- What the public profile shows. The defaults are what it showed before there was a choice.
ALTER TABLE users
    ADD COLUMN profile_projects BOOLEAN NOT NULL DEFAULT TRUE,
    ADD COLUMN profile_languages BOOLEAN NOT NULL DEFAULT TRUE,
    ADD COLUMN profile_activity BOOLEAN NOT NULL DEFAULT TRUE,
    ADD COLUMN profile_streak BOOLEAN NOT NULL DEFAULT TRUE,
    ADD COLUMN profile_links JSONB NOT NULL DEFAULT '[]',
    -- The profile has shown no AI tools since it moved to the site, while this stayed ticked for everyone who never
    -- looked. Now that it does something again, it starts off.
    ALTER COLUMN show_ai_tools SET DEFAULT FALSE;
UPDATE users SET show_ai_tools = FALSE;
