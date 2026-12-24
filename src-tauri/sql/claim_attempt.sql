-- Atomic compare-and-set. Bind the confirmed backend partition, never a UI-supplied
-- account. A successful INSERT must COMMIT before a future bridge may submit.
INSERT INTO open_attempts (account_key, task_id, target_id, task_version, attempt_id)
SELECT t.account_key, t.task_id, t.target_id, t.version, :attempt_id
FROM tasks AS t
WHERE t.account_key = :account_key AND t.task_id = :task_id
  AND t.target_id = :target_id AND t.version = :expected_version
  AND NOT EXISTS (
      SELECT 1 FROM open_attempts AS a
      WHERE a.account_key = t.account_key AND a.target_id = t.target_id
  );
