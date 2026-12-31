-- A person's own coding targets. Progress is computed from the counted totals when asked; nothing is stored about it.
CREATE TABLE goals (
    id BIGSERIAL PRIMARY KEY,
    user_id BIGINT NOT NULL REFERENCES users ON DELETE CASCADE,
    period TEXT NOT NULL CHECK (period IN ('day', 'week')),
    -- NULL: all projects together.
    project TEXT CHECK (char_length(project) BETWEEN 1 AND 200),
    target_secs INT NOT NULL CHECK (target_secs BETWEEN 60 AND 604800),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
-- One target for each period and project.
CREATE UNIQUE INDEX goals_one ON goals (user_id, period, COALESCE(project, ''));
