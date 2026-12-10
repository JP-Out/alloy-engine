-- Only custom presets live here. The factory catalogue is immutable in the core.
CREATE TABLE eq_presets (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL CHECK (length(name) > 0),
    schema_version INTEGER NOT NULL CHECK (schema_version = 1),
    revision INTEGER NOT NULL CHECK (revision BETWEEN 0 AND 4294967295),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;

CREATE TABLE eq_bands (
    preset_id TEXT NOT NULL REFERENCES eq_presets(id) ON DELETE CASCADE,
    band_index INTEGER NOT NULL CHECK (band_index BETWEEN 1 AND 5),
    gain_db INTEGER NOT NULL CHECK (gain_db BETWEEN -7 AND 7),
    frequency_hz INTEGER NOT NULL CHECK (frequency_hz BETWEEN 80 AND 15000),
    bandwidth_raw INTEGER NOT NULL CHECK (
        (band_index IN (1, 5) AND bandwidth_raw = 0)
        OR (band_index BETWEEN 2 AND 4 AND bandwidth_raw BETWEEN 409 AND 12288)
    ),
    PRIMARY KEY (preset_id, band_index)
) STRICT;
