-- Nights the computer was online without anyone using it. The details come
-- from traffic_analytics; only what is slow to work out again is kept here.
CREATE TABLE night_report (
    id INTEGER PRIMARY KEY,
    started_at INTEGER NOT NULL,
    ended_at INTEGER NOT NULL,
    apps INTEGER NOT NULL,
    sites INTEGER NOT NULL,
    bytes INTEGER NOT NULL,
    -- JSON list of names that were never online before.
    new_apps TEXT NOT NULL DEFAULT '[]'
);
