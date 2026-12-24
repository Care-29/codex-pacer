-- Store only a per-account two-window summary, never raw RPC/auth data.
CREATE TABLE quota_state(account_key TEXT PRIMARY KEY, summary TEXT, manual_recovery INTEGER NOT NULL DEFAULT 0 CHECK(manual_recovery IN(0,1)), latched INTEGER NOT NULL DEFAULT 0 CHECK(latched IN(0,1))) WITHOUT ROWID;
CREATE TABLE task_quota(account_key TEXT,task_id TEXT,review INTEGER NOT NULL DEFAULT 0 CHECK(review IN(0,1)),held INTEGER NOT NULL DEFAULT 0 CHECK(held IN(0,1)),PRIMARY KEY(account_key,task_id),FOREIGN KEY(account_key,task_id) REFERENCES tasks ON DELETE CASCADE) WITHOUT ROWID;
PRAGMA user_version=6;
