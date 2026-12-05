ALTER TABLE app_preferences ADD COLUMN settings_json TEXT NOT NULL DEFAULT '{}';
ALTER TABLE window_session ADD COLUMN route_json TEXT;

CREATE TABLE device_identity (
    id TEXT PRIMARY KEY
) STRICT;

CREATE TABLE device_preferences (
    id TEXT PRIMARY KEY REFERENCES device_identity(id),
    custom_display_name TEXT,
    battery_json TEXT NOT NULL DEFAULT '{"mode":"global"}',
    keyboard_json TEXT NOT NULL DEFAULT '{"mode":"global"}'
) STRICT;

CREATE TABLE device_access (
    id TEXT PRIMARY KEY REFERENCES device_identity(id),
    last_access INTEGER NOT NULL CHECK (last_access >= 0)
) STRICT;

CREATE TABLE home_custom_order (
    id TEXT PRIMARY KEY REFERENCES device_identity(id),
    position INTEGER NOT NULL UNIQUE CHECK (position >= 0)
) STRICT;

CREATE TABLE diagnostic_log (
    id INTEGER PRIMARY KEY,
    occurred_at INTEGER NOT NULL DEFAULT (unixepoch()),
    level TEXT NOT NULL,
    component TEXT NOT NULL,
    code TEXT NOT NULL
) STRICT;
