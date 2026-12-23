-- Apply once to an empty, private Pacer database (schema version 0).
-- Every *new connection* must enable foreign_keys before starting a transaction.
PRAGMA foreign_keys = ON;
BEGIN IMMEDIATE;
CREATE TABLE tasks (
    account_key TEXT NOT NULL CHECK (length(trim(account_key)) > 0),
    task_id     TEXT NOT NULL CHECK (length(trim(task_id)) > 0),
    target_id   TEXT NOT NULL CHECK (length(trim(target_id)) > 0),
    body        TEXT NOT NULL CHECK (length(trim(body)) > 0),
    version     INTEGER NOT NULL DEFAULT 1 CHECK (typeof(version) = 'integer' AND version > 0),
    PRIMARY KEY (account_key, task_id),
    UNIQUE (account_key, task_id, target_id, version)
) WITHOUT ROWID;

-- Only *unresolved* claims live here. A row is not a receipt or proof of delivery.
CREATE TABLE open_attempts (
    account_key  TEXT NOT NULL,
    task_id      TEXT NOT NULL,
    target_id    TEXT NOT NULL,
    task_version INTEGER NOT NULL,
    attempt_id   TEXT NOT NULL CHECK (length(trim(attempt_id)) > 0),
    PRIMARY KEY (account_key, task_id),
    UNIQUE (account_key, target_id),
    UNIQUE (attempt_id),
    FOREIGN KEY (account_key, task_id, target_id, task_version)
        REFERENCES tasks (account_key, task_id, target_id, version) ON DELETE RESTRICT
) WITHOUT ROWID;

-- Ordinary edits must be versioned; a claim's FK pins that exact version.
CREATE TRIGGER tasks_guard_update
BEFORE UPDATE ON tasks
WHEN NEW.account_key <> OLD.account_key OR NEW.task_id <> OLD.task_id
     OR NEW.version <> OLD.version + 1
BEGIN
    SELECT RAISE(ABORT, 'immutable task identity or invalid version increment');
END;

PRAGMA user_version = 1;
COMMIT;
