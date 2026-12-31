-- Which consent text the person saw when they ticked these projects and dates. 0: one that did not say a program also
-- gets the window kind totals (docs/window-kinds.md), so its server is given none for them.
ALTER TABLE grant_windows ADD COLUMN window_terms INT NOT NULL DEFAULT 0;

-- Most people have no window_kind events: this says so without reading their log.
CREATE INDEX events_device_window_kind ON events (device_id, ts) WHERE kind = 'window_kind';
