-- A badge shows one project's counted hours to whoever has its address. There is none until the owner makes one, and
-- deleting the row is what turns the address off. The token is the address, so it is kept as it is, to be shown again.
CREATE TABLE badges (
    token TEXT PRIMARY KEY,
    user_id BIGINT NOT NULL REFERENCES users ON DELETE CASCADE,
    project TEXT NOT NULL,
    label TEXT NOT NULL CHECK (char_length(label) BETWEEN 1 AND 40),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (user_id, project)
);
