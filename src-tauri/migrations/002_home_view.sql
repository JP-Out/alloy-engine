CREATE TABLE window_session (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    home_view TEXT NOT NULL CHECK (home_view IN ('grid', 'list')),
    revision INTEGER NOT NULL CHECK (revision BETWEEN 0 AND 4294967295)
) STRICT;

INSERT INTO window_session (singleton, home_view, revision) VALUES (1, 'grid', 0);
