-- Account-partitioned history is independent of the active queue and claim locks.
-- Upgrading does not invent historical receipts or attempts.
CREATE TABLE dispatch_history (
    account_key TEXT NOT NULL,
    task_id TEXT NOT NULL,
    latest_version INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    status TEXT NOT NULL CHECK(status IN ('checking','unknown','not_sent','received','user_confirmed','cancelled')),
    PRIMARY KEY(account_key,task_id)
) WITHOUT ROWID;
CREATE INDEX dispatch_history_order ON dispatch_history(account_key,updated_at DESC,task_id);
CREATE INDEX dispatch_history_expiry ON dispatch_history(updated_at);
CREATE TABLE dispatch_versions (
    account_key TEXT NOT NULL,
    task_id TEXT NOT NULL,
    version INTEGER NOT NULL,
    target_id TEXT NOT NULL,
    title TEXT,
    project_id TEXT,
    project_name TEXT,
    due INTEGER,
    body TEXT NOT NULL,
    PRIMARY KEY(account_key,task_id,version),
    FOREIGN KEY(account_key,task_id) REFERENCES dispatch_history(account_key,task_id) ON DELETE CASCADE
) WITHOUT ROWID;
CREATE TABLE dispatch_attempts (
    account_key TEXT NOT NULL,
    task_id TEXT NOT NULL,
    version INTEGER NOT NULL,
    attempt_id TEXT NOT NULL UNIQUE,
    started_at INTEGER,
    reserved_at INTEGER,
    ended_at INTEGER,
    status TEXT NOT NULL CHECK(status IN ('checking','reserved','unknown','not_sent','received','user_confirmed','cancelled')),
    reason TEXT,
    queue_id TEXT,
    PRIMARY KEY(account_key,task_id,attempt_id),
    FOREIGN KEY(account_key,task_id,version) REFERENCES dispatch_versions(account_key,task_id,version) ON DELETE CASCADE,
    CHECK((status='received' AND queue_id IS NOT NULL) OR (status<>'received' AND queue_id IS NULL))
) WITHOUT ROWID;
CREATE INDEX dispatch_attempts_order ON dispatch_attempts(account_key,task_id,started_at DESC,attempt_id);
PRAGMA user_version=8;
