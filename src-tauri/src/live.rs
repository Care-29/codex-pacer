//! Atomic editor for scheduled native-queue messages. No transport in the core.
use crate::{taskdesk::When, validate, Epoch, Error, Result, Runtime};
use rusqlite::{params, TransactionBehavior};

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Message {
    pub id: String,
    pub version: Option<i64>,
    pub target: String,
    pub body: String,
    pub when: When,
    /// Explicit first-use acknowledgement, not a client-side copy of the preference.
    pub accept_queue: bool,
}
fn queue_accepted(db: &rusqlite::Connection, key: &str) -> Result<bool> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM desktop_queue_consent WHERE account_key=?)",
        [key],
        |row| row.get(0),
    )?)
}

impl Runtime {
    pub fn desktop_queue_accepted(&self, e: &Epoch) -> Result<bool> {
        let key = self.authorize(e)?;
        if !key.starts_with("desktop/") {
            return Err(Error::NotReady);
        }
        queue_accepted(&self.store.db, key)
    }

    pub fn save_message(&mut self, e: &Epoch, msg: Message, now: i64) -> Result<i64> {
        let k = self.authorize(e)?.to_owned();
        if !k.starts_with("desktop/") || now < 0 {
            return Err(Error::NotReady);
        }
        validate(&msg.id, 256)?;
        validate(&msg.target, 256)?;
        validate(&msg.body, 1 << 20)?;
        let (kind, due) = match msg.when {
            When::At { at } if at > now => ("at", at),
            When::After { seconds } if seconds > 0 => (
                "relative",
                now.checked_add(i64::try_from(seconds).map_err(|_| Error::Invalid)?)
                    .ok_or(Error::Invalid)?,
            ),
            _ => return Err(Error::Invalid),
        };
        let tx = self
            .store
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        // Only a committed task may record the first acknowledgement.
        if msg.accept_queue {
            tx.execute(
                "INSERT OR IGNORE INTO desktop_queue_consent(account_key) VALUES(?)",
                [&k],
            )?;
        } else if !queue_accepted(&tx, &k)? {
            return Err(Error::NotReady);
        }
        // A new task cannot reuse a retained history identity.
        if msg.version.is_none()
            && tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM dispatch_history WHERE account_key=? AND task_id=?)",
                params![k, msg.id],
                |r| r.get::<_, bool>(0),
            )?
        {
            return Err(Error::Conflict);
        }
        let n = if let Some(v) = msg.version {
            tx.execute("UPDATE tasks SET body=?,target_id=?,version=version+1 WHERE account_key=? AND task_id=? AND version=?",params![msg.body,msg.target,k,msg.id,v])?
        } else {
            tx.execute(
                "INSERT INTO tasks(account_key,task_id,target_id,body) VALUES(?,?,?,?)",
                params![k, msg.id, msg.target, msg.body],
            )?
        };
        if n != 1 {
            return Err(Error::Conflict);
        }
        tx.execute("INSERT INTO plans(account_key,task_id,kind,due,enqueue) VALUES(?,?,?,?,1) ON CONFLICT(account_key,task_id) DO UPDATE SET kind=excluded.kind,due=excluded.due,cycle=NULL,enqueue=1",params![k,msg.id,kind,due])?;
        tx.execute(
            "DELETE FROM desktop_wait WHERE account_key=? AND task_id=?",
            params![k, msg.id],
        )?;
        tx.commit()?;
        Ok(due)
    }
    // Persist the unavailable time after each deadline. Ordinary online waiting
    // (quota or guard) does not consume the missed-send allowance.
    pub fn desktop_gaps(
        &mut self,
        e: &Epoch,
        now: i64,
    ) -> Result<std::collections::HashMap<String, u64>> {
        let k = self.authorize(e)?.to_owned();
        if !k.starts_with("desktop/") || now < 0 {
            return Err(Error::Invalid);
        }
        let tx = self
            .store
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute("INSERT INTO desktop_wait(account_key,task_id,checked,missed)
   SELECT account_key,task_id,?2,CASE WHEN paused=1 THEN 0 ELSE min(3601,?2-due) END FROM plans
   WHERE account_key=?1 AND due<=?2
   ON CONFLICT(account_key,task_id) DO UPDATE SET
    missed=CASE WHEN ?2<checked THEN 3601 WHEN ?2-checked<=3 OR EXISTS(SELECT 1 FROM plans p WHERE p.account_key=?1 AND p.task_id=excluded.task_id AND paused=1) THEN missed ELSE min(3601,missed+max(0,?2-max(checked,(SELECT p.due FROM plans p WHERE p.account_key=?1 AND p.task_id=excluded.task_id)))) END,checked=?2
    WHERE checked!=?2",params![k,now])?;
        let out = {
            let mut st =
                tx.prepare("SELECT task_id,missed FROM desktop_wait WHERE account_key=?")?;
            let result = st
                .query_map([k], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<_>>()?;
            result
        };
        tx.commit()?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn msg() -> Message {
        Message {
            id: "sample".into(),
            target: "target".into(),
            body: "example".into(),
            version: None,
            when: When::After { seconds: 5 },
            accept_queue: true,
        }
    }
    #[test]
    fn consent_requires_a_successful_save_and_is_scoped_to_the_current_account() {
        let mut r = Runtime::new(crate::Store::memory().unwrap());
        let bind = |r: &mut Runtime, account| {
            let p = r.observe_desktop(true);
            let e = r.confirm_identity(&p, account).unwrap();
            r.finish_sync(&e).unwrap();
            e
        };
        let e = bind(&mut r, "desktop/a");
        assert!(!r.desktop_queue_accepted(&e).unwrap());
        // An edit conflict occurs after the preference insert. Both must roll back.
        assert!(r
            .save_message(
                &e,
                Message {
                    version: Some(9),
                    ..msg()
                },
                10
            )
            .is_err());
        assert!(!r.desktop_queue_accepted(&e).unwrap());
        assert_eq!(r.save_message(&e, msg(), 10).unwrap(), 15);
        let next = || Message {
            id: "next".into(),
            accept_queue: false,
            ..msg()
        };
        assert_eq!(r.save_message(&e, next(), 20).unwrap(), 25);
        assert_eq!(
            r.save_message(
                &e,
                Message {
                    version: Some(1),
                    when: When::At { at: 55 },
                    ..next()
                },
                30
            )
            .unwrap(),
            55
        );
        assert_eq!(r.plans(&e).unwrap().len(), 2);
        let other = bind(&mut r, "desktop/b");
        assert!(r.desktop_queue_accepted(&e).is_err());
        assert!(r.save_message(&e, msg(), 30).is_err());
        assert!(!r.desktop_queue_accepted(&other).unwrap());
        assert!(r.save_message(&other, next(), 30).is_err());
        assert!(r.plans(&other).unwrap().is_empty());
        let again = bind(&mut r, "desktop/a");
        assert!(r.desktop_queue_accepted(&again).unwrap());
    }

    #[cfg(unix)]
    #[test]
    fn consent_survives_restart_without_a_pending_task() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("private");
        let open = || {
            let mut r = Runtime::new(crate::Store::open_private(&path).unwrap());
            let p = r.observe_desktop(true);
            let e = r.confirm_identity(&p, "desktop/test").unwrap();
            r.finish_sync(&e).unwrap();
            (r, e)
        };
        {
            let (mut r, e) = open();
            r.save_message(&e, msg(), 10).unwrap();
            let attempt = r.reserve(&e, "sample", "target", 1).unwrap();
            r.received(&e, &attempt).unwrap();
        }
        let (mut r, e) = open();
        assert!(r.snapshot().unwrap().tasks.is_empty());
        assert!(r.desktop_queue_accepted(&e).unwrap());
        assert_eq!(
            r.save_message(
                &e,
                Message {
                    accept_queue: false,
                    ..msg()
                },
                20
            )
            .unwrap(),
            25
        );
    }

    #[test]
    fn reviewed_queue_is_atomic_scoped_and_pinned() {
        let mut r = Runtime::new(crate::Store::memory().unwrap());
        let p = r.observe_desktop(true);
        let e = r.confirm_identity(&p, "desktop/example").unwrap();
        r.finish_sync(&e).unwrap();
        assert!(r
            .save_message(
                &e,
                Message {
                    accept_queue: false,
                    ..msg()
                },
                10
            )
            .is_err());
        assert!(r
            .save_message(
                &e,
                Message {
                    when: When::At { at: 10 },
                    ..msg()
                },
                10
            )
            .is_err());
        assert!(r.snapshot().unwrap().tasks.is_empty());
        r.save_message(&e, msg(), 10).unwrap();
        let plan = r.plans(&e).unwrap().remove(0);
        assert!(plan.queued);
        assert_eq!(plan.due, 15);
        assert_eq!(r.desktop_gaps(&e, 3615).unwrap()["sample"], 3600);
        assert_eq!(r.desktop_gaps(&e, 3620).unwrap()["sample"], 3601);
        let a = r.reserve(&e, "sample", "target", 1).unwrap();
        assert!(r
            .save_message(
                &e,
                Message {
                    version: Some(1),
                    ..msg()
                },
                30
            )
            .is_err());
        assert!(r.reserve(&e, "sample", "target", 1).is_err());
        r.received(&e, &a).unwrap();
        assert!(r.desktop_gaps(&e, 3621).unwrap().is_empty());
    }
}
