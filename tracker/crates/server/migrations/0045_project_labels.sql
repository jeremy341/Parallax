-- The owner's own colour, description and tags for a project. Kept under the id they were saved with, so an unmerge
-- brings them back; a renamed or merged project reads them through its aliases.
CREATE TABLE project_labels (
    user_id BIGINT NOT NULL REFERENCES users ON DELETE CASCADE,
    project TEXT NOT NULL,
    color TEXT NOT NULL DEFAULT '',
    description TEXT NOT NULL DEFAULT '' CHECK (char_length(description) <= 160),
    tags TEXT[] NOT NULL DEFAULT '{}' CHECK (cardinality(tags) <= 5),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, project)
);

-- Descriptions and tags are on the public profile only once the person turns this on.
ALTER TABLE users ADD COLUMN profile_project_details BOOLEAN NOT NULL DEFAULT FALSE;
