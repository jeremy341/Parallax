-- Monthly goals, goals for some languages, and days off. Goals made before are for all languages, every day.
ALTER TABLE goals
    ADD COLUMN languages TEXT[] NOT NULL DEFAULT '{}',
    -- Weekdays a daily goal does not count: 1 for Monday to 7 for Sunday.
    ADD COLUMN days_off SMALLINT[] NOT NULL DEFAULT '{}',
    DROP CONSTRAINT goals_period_check,
    DROP CONSTRAINT goals_target_secs_check,
    ADD CONSTRAINT goals_period_check CHECK (period IN ('day', 'week', 'month')),
    ADD CONSTRAINT goals_target_secs_check CHECK (target_secs BETWEEN 60 AND 2678400);
DROP INDEX goals_one;
-- One target for each period, project and set of languages.
CREATE UNIQUE INDEX goals_one ON goals (user_id, period, COALESCE(project, ''), languages);
