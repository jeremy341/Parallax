-- What each account stored in a UTC day, for the daily upload limits. Old days are cleared by the cleanup job.
CREATE TABLE upload_usage (
    user_id BIGINT NOT NULL REFERENCES users ON DELETE CASCADE,
    day DATE NOT NULL,
    rows BIGINT NOT NULL,
    bytes BIGINT NOT NULL,
    PRIMARY KEY (user_id, day)
);

-- Editor heartbeats made project rows only for people who start new projects hidden (0022), so everyone else's
-- editor-only projects were public and missing from the list that hides them. Give each a row under its current name,
-- hidden or not as the person's preference says now; existing rows keep their choice.
INSERT INTO projects (user_id, id, repo_url, hidden, first_seen, last_seen)
SELECT x.user_id, x.id,
       CASE WHEN x.id ~ '^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$' THEN 'https://github.com/' || x.id
            WHEN x.id ~ '^[A-Za-z0-9_-]*\.[A-Za-z0-9_.-]*/[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$' THEN 'https://' || x.id
       END,
       x.hidden, x.first_seen, x.last_seen
FROM (
    SELECT h.user_id, COALESCE(a.canonical, h.project) AS id, u.hide_projects AS hidden,
           min(h.time) AS first_seen, max(h.time) AS last_seen
    FROM heartbeats h
    JOIN users u ON u.id = h.user_id
    LEFT JOIN project_aliases a ON a.user_id = h.user_id AND a.alias = h.project
    WHERE h.project <> ''
    GROUP BY 1, 2, 3
) x
ON CONFLICT (user_id, id) DO NOTHING;
