-- Simulation bookkeeping only. These records never authorize native Codex calls.
CREATE TABLE fixture_clock(account_key TEXT PRIMARY KEY, last_at INTEGER NOT NULL, online INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE fixture_gap(account_key TEXT, task_id TEXT, seconds INTEGER NOT NULL,
 PRIMARY KEY(account_key, task_id), FOREIGN KEY(account_key,task_id) REFERENCES tasks ON DELETE CASCADE) WITHOUT ROWID;
CREATE TABLE fixture_evidence(attempt_id TEXT PRIMARY KEY REFERENCES open_attempts(attempt_id) ON DELETE CASCADE,
 account_key TEXT NOT NULL, task_id TEXT NOT NULL, target_id TEXT NOT NULL, version INTEGER NOT NULL, accepted INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE fixture_failed(account_key TEXT, task_id TEXT, PRIMARY KEY(account_key,task_id),
 FOREIGN KEY(account_key,task_id) REFERENCES tasks ON DELETE CASCADE) WITHOUT ROWID;
PRAGMA user_version=4;
