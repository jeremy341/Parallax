-- Most people have no window_kind events: this says so without reading their log.
CREATE INDEX events_device_window_kind ON events (device_id, ts) WHERE kind = 'window_kind';
