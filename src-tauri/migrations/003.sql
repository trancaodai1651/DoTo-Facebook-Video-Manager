ALTER TABLE deletion_jobs ADD COLUMN outside INTEGER NOT NULL DEFAULT 0 CHECK(outside IN (0,1));
ALTER TABLE deletion_items ADD COLUMN accept_changed INTEGER NOT NULL DEFAULT 0 CHECK(accept_changed IN (0,1));
PRAGMA user_version=3;
