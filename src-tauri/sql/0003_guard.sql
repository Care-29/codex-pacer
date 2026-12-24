-- Rule configuration and cycle-bound decisions are private to one Pacer partition.
CREATE TABLE guard_settings (
 account_key TEXT PRIMARY KEY NOT NULL,
 version INTEGER NOT NULL CHECK(version>0),
 rules TEXT NOT NULL,
 state TEXT
) WITHOUT ROWID;
PRAGMA user_version = 3;
