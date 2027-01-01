-- Friend boards: people who joined by an invite see each other's totals and streak, nothing else.
CREATE TABLE boards (
    id BIGSERIAL PRIMARY KEY,
    owner_id BIGINT NOT NULL REFERENCES users ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (char_length(name) BETWEEN 1 AND 64),
    -- The invite. Kept as it is so the owner can be shown it again; renewing replaces it.
    code TEXT NOT NULL UNIQUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX boards_owner ON boards (owner_id);

-- The owner is a member too.
CREATE TABLE board_members (
    board_id BIGINT NOT NULL REFERENCES boards ON DELETE CASCADE,
    user_id BIGINT NOT NULL REFERENCES users ON DELETE CASCADE,
    joined_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (board_id, user_id)
);
CREATE INDEX board_members_user ON board_members (user_id);
