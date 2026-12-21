ALTER TABLE scan_sessions ADD COLUMN include_outside INTEGER NOT NULL DEFAULT 1 CHECK(include_outside IN (0,1));
PRAGMA user_version=4;
