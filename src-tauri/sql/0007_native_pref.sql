-- G06 stores only the per-account preference; never native conversations or event history.
CREATE TABLE native_work_pref(account_key TEXT PRIMARY KEY, ask_again INTEGER NOT NULL CHECK(ask_again IN (0,1))) WITHOUT ROWID;
PRAGMA user_version=7;
