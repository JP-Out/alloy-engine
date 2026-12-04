CREATE TABLE app_preferences (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    theme TEXT NOT NULL CHECK (theme IN ('system', 'light', 'dark')),
    revision INTEGER NOT NULL CHECK (revision BETWEEN 0 AND 4294967295)
) STRICT;

INSERT INTO app_preferences (singleton, theme, revision) VALUES (1, 'system', 0);
