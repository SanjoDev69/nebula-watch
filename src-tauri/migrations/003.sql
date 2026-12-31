ALTER TABLE calendar_feeds ADD COLUMN last_error TEXT NOT NULL DEFAULT '';
PRAGMA user_version=3;
