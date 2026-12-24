-- Read-only reconciliation work for the confirmed partition.
-- No payloads, no deletion, no reset to dispatchable, no automatic replay.
SELECT task_id, target_id, task_version, attempt_id
FROM open_attempts
WHERE account_key = :account_key
ORDER BY task_id;
