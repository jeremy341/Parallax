-- Editor heartbeats made no project rows, so a project only an editor reported stayed public for people who
-- start new projects hidden. Give each a hidden row under its current name; existing rows keep their choice.
INSERT INTO projects (user_id, id, repo_url, hidden, first_seen, last_seen)
SELECT x.user_id, x.id,
       CASE WHEN x.id ~ '^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$' THEN 'https://github.com/' || x.id
            WHEN x.id ~ '^[A-Za-z0-9_-]*\.[A-Za-z0-9_.-]*/[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$' THEN 'https://' || x.id
       END,
       TRUE, x.first_seen, x.last_seen
FROM (
    SELECT h.user_id, COALESCE(a.canonical, h.project) AS id, min(h.time) AS first_seen, max(h.time) AS last_seen
    FROM heartbeats h
    JOIN users u ON u.id = h.user_id AND u.hide_projects
    LEFT JOIN project_aliases a ON a.user_id = h.user_id AND a.alias = h.project
    WHERE h.project <> ''
    GROUP BY 1, 2
) x
ON CONFLICT (user_id, id) DO NOTHING;
