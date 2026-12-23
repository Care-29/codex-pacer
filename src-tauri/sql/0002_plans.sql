-- Executed in the store's migration transaction. Existing drafts remain unscheduled.
CREATE TABLE plans (
 seq INTEGER PRIMARY KEY AUTOINCREMENT,
 account_key TEXT NOT NULL,
 task_id TEXT NOT NULL,
 kind TEXT NOT NULL CHECK(kind IN ('at','relative','five','week')),
 due INTEGER NOT NULL,
 cycle INTEGER CHECK (cycle IS NULL OR cycle >= 0),
 enqueue INTEGER NOT NULL CHECK(enqueue IN (0,1)),
 paused INTEGER NOT NULL DEFAULT 0 CHECK(paused IN (0,1)),
 UNIQUE(account_key,task_id),
 CHECK((kind IN ('at','relative') AND cycle IS NULL) OR (kind IN ('five','week') AND cycle IS NOT NULL)),
 FOREIGN KEY(account_key,task_id) REFERENCES tasks(account_key,task_id) ON DELETE CASCADE
);
PRAGMA user_version = 2;
