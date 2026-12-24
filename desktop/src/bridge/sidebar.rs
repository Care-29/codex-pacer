//! Read desktop sidebar metadata in the same snapshot as the session marker.
//! This layer only decorates a copy of the verified conversation directory.
use super::{with_host, Identity, Res, Thread};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Serialize)]
pub struct Project {
    id: String,
    name: String,
    roots: Vec<String>,
    created_at: Option<CreatedAt>,
}

// Local projects record Unix milliseconds, ChatGPT projects use ISO 8601.
#[derive(Deserialize, Serialize)]
#[serde(untagged)]
enum CreatedAt {
    Millis(i64),
    Iso(String),
}

#[derive(Deserialize)]
struct Entry {
    id: String,
    name: String,
    #[serde(default, rename = "rootPaths")]
    roots: Vec<String>,
    #[serde(rename = "createdAt")]
    created_at: Option<CreatedAt>,
}

#[derive(Deserialize)]
struct Cloud {
    projects: Vec<Entry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Assignment {
    project_kind: String,
    project_id: String,
}

fn setting<T: serde::de::DeserializeOwned + Default>(c: &Connection, key: &str) -> Res<T> {
    let row: Option<String> = c
        .query_row("SELECT value FROM settings WHERE key=?", [key], |r| {
            r.get(0)
        })
        .optional()
        .map_err(|_| "sidebar")?;
    match row {
        Some(raw) => serde_json::from_str(&raw).map_err(|_| "sidebar"),
        None => Ok(T::default()),
    }
}

pub fn load(owner: &Identity, threads: &mut [Thread]) -> Res<Vec<Project>> {
    with_host(|c, current| {
        if &current != owner {
            return Err("changed");
        }
        read(c, &owner.account, threads)
    })
}

fn read(c: &Connection, account: &str, threads: &mut [Thread]) -> Res<Vec<Project>> {
    let order: Option<Vec<String>> = setting(c, "unified-sidebar-project-order-v1")?;
    let mut local: HashMap<String, Entry> = setting(c, "local-projects")?;
    let mut cloud: HashMap<String, Cloud> = setting(c, "chatgpt-sidebar-state-v2")?;
    let mut online: HashMap<_, _> = cloud
        .remove(account)
        .into_iter()
        .flat_map(|state| state.projects)
        .map(|entry| (entry.id.clone(), entry))
        .collect();
    let assignments: HashMap<String, Assignment> = setting(c, "thread-project-assignments")?;
    let standalone: HashSet<String> = setting(c, "projectless-thread-ids")?;
    let mut projects = Vec::new();
    let mut visible = HashMap::new();
    for key in order.ok_or("sidebar")? {
        // Removing entries also deduplicates stale order keys. Preserve different
        // projects with the same name or the same workspace roots.
        let entry = if let Some(id) = key.strip_prefix("codex:project:") {
            let Some(entry) = local.remove(id).filter(|p| p.id == id) else {
                continue;
            };
            visible.insert(entry.id.clone(), key.clone());
            entry
        } else if let Some(id) = key.strip_prefix("chatgpt:project:") {
            let Some(entry) = online.remove(id) else {
                continue;
            };
            entry
        } else {
            continue;
        };
        projects.push(Project {
            id: key,
            name: entry.name,
            roots: entry.roots,
            created_at: entry.created_at,
        });
    }
    for thread in threads {
        thread.project = assignments
            .get(&thread.id)
            .filter(|a| a.project_kind == "local" && !standalone.contains(&thread.id))
            .and_then(|a| visible.get(&a.project_id))
            .cloned();
        thread.project_name = thread.project.as_ref().and_then(|id| {
            projects
                .iter()
                .find(|p| &p.id == id)
                .map(|p| p.name.clone())
        });
    }
    Ok(projects)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn sidebar_uses_account_order_ids_and_membership_instead_of_cwd() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT)")
            .unwrap();
        let settings = [
            (
                "unified-sidebar-project-order-v1",
                json!([
                    "codex:project:b",
                    "chatgpt:project:x",
                    "chatgpt:project:other",
                    "codex:project:a",
                    "codex:project:b",
                    "codex:project:gone"
                ]),
            ),
            (
                "local-projects",
                json!({
                    "a":{"id":"a","name":"Same","rootPaths":["/workspace"]},
                    "b":{"id":"b","name":"Same","rootPaths":["/workspace","/second"],"createdAt":1700000000000_i64},
                    "hidden":{"id":"hidden","name":"Hidden","rootPaths":["/other"]}
                }),
            ),
            (
                "chatgpt-sidebar-state-v2",
                json!({
                    "current":{"projects":[{"id":"x","name":"Online","createdAt":"2025-01-02T03:04:05Z"}]},
                    "other-account":{"projects":[{"id":"other","name":"Other"}]}
                }),
            ),
            (
                "thread-project-assignments",
                json!({
                    "one":{"projectKind":"local","projectId":"b"},
                    "two":{"projectKind":"local","projectId":"hidden"},
                    "three":{"projectKind":"local","projectId":"a"}
                }),
            ),
            ("projectless-thread-ids", json!(["three"])),
        ];
        for (key, value) in settings {
            db.execute(
                "INSERT INTO settings VALUES (?,?)",
                [key, &value.to_string()],
            )
            .unwrap();
        }
        let mut threads = ["one", "two", "three", "four"].map(|id| Thread {
            id: id.to_owned(),
            cwd: "/unrelated".into(),
            project: None,
            history_project_id: None,
            project_name: None,
            title: "Example".into(),
            updated: 1,
        });
        let rows = read(&db, "current", &mut threads).unwrap();
        assert_eq!(
            rows.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
            ["Same", "Online", "Same"]
        );
        assert_eq!(rows[0].roots, ["/workspace", "/second"]);
        assert!(matches!(
            rows[0].created_at,
            Some(CreatedAt::Millis(1700000000000))
        ));
        assert!(matches!(rows[1].created_at, Some(CreatedAt::Iso(_))));
        assert!(rows[2].created_at.is_none());
        assert!(rows[1].roots.is_empty());
        assert_eq!(rows[2].id, "codex:project:a");
        assert_eq!(threads[0].project.as_deref(), Some("codex:project:b"));
        assert_eq!(threads[0].cwd, "/unrelated");
        assert!(threads[1..].iter().all(|t| t.project.is_none()));
        db.execute(
            "DELETE FROM settings WHERE key='unified-sidebar-project-order-v1'",
            [],
        )
        .unwrap();
        assert!(matches!(read(&db, "current", &mut threads), Err("sidebar")));
    }
}
