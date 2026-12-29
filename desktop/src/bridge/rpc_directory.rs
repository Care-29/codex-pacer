//! Use indexed App Server thread metadata only for IDs whose desktop ownership
//! was established by the local read-only index. Account-visible RPC results
//! alone do not prove creator ownership; never use preview or full history.
use super::{Res, Rpc, Thread};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

// Keep request/response size and time bounded. The stdio transport has a
// 4 MiB total read budget and a deadline shared with account/usage validation.
// A directory above this size keeps the authenticated legacy metadata path;
// each attempted submission still requires the original exact-target RPC.
const BATCH: usize = 24;
const MAX_CANDIDATES: usize = 240;
const MAX_PAGES: usize = 40;
const MAX_CURSOR_BYTES: usize = 4096;

/// Only previously established exact IDs and cwd are eligible. Older App
/// Server versions may omit optional evidence; explicit conflicts always
/// disqualify the result. No source, parent or status inference from a title.
pub(super) fn target_matches(row: &Value, known: &Thread) -> bool {
    let matches_if_present = |field: &str, expected: &str| {
        row.get(field)
            .is_none_or(|v| v.is_null() || v.as_str() == Some(expected))
    };
    row["id"] == known.id
        && row["cwd"].as_str().is_some_and(|cwd| {
            #[cfg(windows)]
            {
                crate::windows::same_directory(&known.cwd, cwd)
            }
            #[cfg(not(windows))]
            {
                cwd == known.cwd
            }
        })
        && matches_if_present("originator", "Codex Desktop")
        && matches_if_present("source", "vscode")
        && row.get("ephemeral").is_none_or(|v| v == false)
        && row["attachedToThreadId"].is_null()
        && row["parentThreadId"].is_null()
        && row["threadSource"].as_str().is_none_or(|s| {
            !matches!(
                s,
                "guardian_review" | "guardianReview" | "subagent" | "subAgent"
            )
        })
}

/// Bulk metadata lookup must have the concrete fields supported by today's
/// bundled server. Missing optional name uses the proven local title, never
/// the preview. Different IDs, duplicate IDs, malformed metadata, conflicting
/// ownership/source evidence or a broken cursor fail closed.
fn merge(row: &Value, known: &Thread) -> Res<Thread> {
    if !target_matches(row, known)
        || row["source"] != "vscode"
        || row["originator"] != "Codex Desktop"
        || row["ephemeral"] != false
    {
        return Err("read_failed");
    }
    let mut merged = known.clone();
    merged.updated = row["updatedAt"]
        .as_i64()
        .filter(|n| *n > 0)
        .ok_or("read_failed")?;
    match row.get("name") {
        None | Some(Value::Null) => {}
        Some(Value::String(name)) if name.trim().is_empty() => {}
        Some(Value::String(name)) => merged.title = name.chars().take(100).collect(),
        _ => return Err("read_failed"),
    }
    Ok(merged)
}

/// Prefer RPC metadata for the directory; return only the intersection of
/// account-bound exact IDs and successful RPC rows. A successful listing that
/// omits a candidate is not an entitlement to select that conversation.
/// Explicit method/parameter incompatibility on the first call only retains
/// the original local metadata; never fall back on a partial or corrupt reply.
pub(super) fn refresh(rpc: &mut Rpc, legacy: Vec<Thread>) -> Res<Vec<Thread>> {
    let unique: HashSet<&str> = legacy.iter().map(|t| t.id.as_str()).collect();
    if unique.len() != legacy.len() {
        return Err("read_failed");
    }
    if legacy.len() > MAX_CANDIDATES {
        return Ok(legacy);
    }
    let mut result = Vec::with_capacity(legacy.len());
    let mut calls = 0;
    for chunk in legacy.chunks(BATCH) {
        let allowed: HashMap<&str, &Thread> = chunk.iter().map(|t| (t.id.as_str(), t)).collect();
        let ids: Vec<&str> = chunk.iter().map(|t| t.id.as_str()).collect();
        let mut returned = HashSet::new();
        let mut cursors = HashSet::new();
        let mut cursor: Option<String> = None;
        loop {
            calls += 1;
            if calls > MAX_PAGES {
                return Err("read_failed");
            }
            let mut params = json!({
                "currentAccountOnly": true,
                "includedThreadIds": ids,
                "archived": false,
                "sourceKinds": ["vscode"],
                "useStateDbOnly": true,
                "sortKey": "updated_at",
                "sortDirection": "desc",
                "limit": chunk.len()
            });
            if let Some(cursor) = &cursor {
                params["cursor"] = json!(cursor);
            }
            let page = match rpc(100 + calls as u32, "thread/list", params) {
                Ok(page) => page,
                Err("directory_unsupported") if calls == 1 => return Ok(legacy),
                Err("directory_unsupported") => return Err("read_failed"),
                Err(reason) => return Err(reason),
            };
            let rows = page["data"].as_array().ok_or("read_failed")?;
            if rows.len() > chunk.len() {
                return Err("read_failed");
            }
            for row in rows {
                let id = row["id"].as_str().ok_or("read_failed")?;
                let known = allowed.get(id).ok_or("read_failed")?;
                if !returned.insert(id.to_owned()) {
                    return Err("read_failed");
                }
                result.push(merge(row, known)?);
            }
            cursor = match page.get("nextCursor") {
                None | Some(Value::Null) => break,
                Some(Value::String(c))
                    if !c.is_empty()
                        && c.len() <= MAX_CURSOR_BYTES
                        && cursors.insert(c.clone()) =>
                {
                    Some(c.clone())
                }
                _ => return Err("read_failed"),
            };
        }
    }
    result.sort_by(|a, b| b.updated.cmp(&a.updated).then_with(|| a.id.cmp(&b.id)));
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn known(id: &str) -> Thread {
        Thread {
            id: id.into(),
            cwd: "/fixture".into(),
            project: None,
            history_project_id: None,
            project_name: None,
            title: "local title".into(),
            updated: 1,
        }
    }
    fn row(id: &str, name: Option<&str>, at: i64) -> Value {
        json!({
            "id": id, "cwd": "/fixture", "originator": "Codex Desktop",
            "source": "vscode", "ephemeral": false, "threadSource": "user",
            "parentThreadId": null, "attachedToThreadId": null,
            "name": name, "updatedAt": at, "preview": "PRIVATE fixture marker",
            "projectId": "not-GUI-project-id", "turns": [],
        })
    }
    #[test]
    fn scoped_metadata_uses_rpc_title_and_time_never_preview_or_project_guess() {
        let rows = vec![known("a"), known("missing"), known("b")];
        let result = refresh(&mut |_, method, p| {
            assert_eq!(method, "thread/list");
            assert_eq!(p["currentAccountOnly"], true);
            assert_eq!(p["archived"], false);
            assert_eq!(p["sourceKinds"], json!(["vscode"]));
            assert_eq!(p["useStateDbOnly"], true);
            assert_eq!(p["includedThreadIds"], json!(["a", "missing", "b"]));
            Ok(json!({"data":[row("a",None,13),row("b",Some("new title"),15)],"nextCursor":null}))
        }, rows).unwrap();
        assert_eq!(
            result.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
            vec!["b", "a"]
        );
        assert_eq!(result[0].title, "new title");
        assert_eq!(result[1].title, "local title");
        assert_eq!(result[0].updated, 15);
        assert!(result[0].project.is_none());
        assert!(!serde_json::to_string(&result)
            .unwrap()
            .contains("PRIVATE fixture marker"));
    }
    #[test]
    fn batches_and_pagination_keep_exact_ids_and_same_name_targets() {
        let legacy: Vec<_> = (0..BATCH + 1).map(|i| known(&format!("t{i:03}"))).collect();
        let mut calls = 0;
        let result = refresh(
            &mut |_, _, p| {
                calls += 1;
                let ids = p["includedThreadIds"].as_array().unwrap();
                assert!(ids.len() <= BATCH);
                let rows: Vec<_> = ids
                    .iter()
                    .map(|id| row(id.as_str().unwrap(), Some("same"), 10))
                    .collect();
                match calls {
                    1 => Ok(json!({"data": &rows[..1], "nextCursor": "next"})),
                    2 => {
                        assert_eq!(p["cursor"], "next");
                        Ok(json!({"data": &rows[1..], "nextCursor":null}))
                    }
                    3 => {
                        assert!(p.get("cursor").is_none());
                        Ok(json!({"data": rows, "nextCursor":null}))
                    }
                    _ => panic!("too many requests"),
                }
            },
            legacy,
        )
        .unwrap();
        assert_eq!(calls, 3);
        assert_eq!(result.len(), BATCH + 1);
        assert_eq!(result[0].id, "t000");
        assert_eq!(result.last().unwrap().id, format!("t{BATCH:03}"));
    }
    #[test]
    fn conflicts_foreign_ids_and_bad_metadata_never_fall_back() {
        for (key, value) in [
            ("id", json!("foreign")),
            ("cwd", json!("/other")),
            ("source", json!("cli")),
            ("originator", json!("other")),
            ("ephemeral", json!(true)),
            ("parentThreadId", json!("parent")),
            ("attachedToThreadId", json!("parent")),
            ("threadSource", json!("guardian_review")),
            ("threadSource", json!("subagent")),
            ("updatedAt", json!(-1)),
            ("name", json!(7)),
        ] {
            let mut bad = row("a", None, 5);
            bad[key] = value;
            assert!(
                matches!(
                    refresh(&mut |_, _, _| Ok(json!({"data":[bad]})), vec![known("a")]),
                    Err("read_failed")
                ),
                "{key}"
            );
        }
        let a = row("a", None, 5);
        assert!(refresh(
            &mut |_, _, _| Ok(json!({"data":[a,a]})),
            vec![known("a"), known("b")]
        )
        .is_err());
        assert!(refresh(
            &mut |_, _, _| Ok(json!({"data":[],"nextCursor":"cycle"})),
            vec![known("a")]
        )
        .is_err());
        assert!(refresh(
            &mut |_, _, _| Ok(json!({"data":[],"nextCursor":123})),
            vec![known("a")]
        )
        .is_err());
        assert!(refresh(
            &mut |_, _, _| Ok(json!({"wrongField":[]})),
            vec![known("a")]
        )
        .is_err());
    }
    #[test]
    fn only_initial_explicit_unsupported_or_known_capacity_uses_legacy() {
        let original = refresh(
            &mut |_, _, _| Err("directory_unsupported"),
            vec![known("a")],
        )
        .unwrap();
        assert_eq!(original[0].title, "local title");
        assert!(matches!(
            refresh(&mut |_, _, _| Err("read_timeout"), vec![known("a")]),
            Err("read_timeout")
        ));
        assert!(matches!(
            refresh(&mut |_, _, _| Err("login"), vec![known("a")]),
            Err("login")
        ));
        let mut calls = 0;
        assert!(matches!(
            refresh(
                &mut |_, _, _| {
                    calls += 1;
                    if calls == 1 {
                        Ok(json!({"data":[],"nextCursor":"more"}))
                    } else {
                        Err("directory_unsupported")
                    }
                },
                vec![known("a")]
            ),
            Err("read_failed")
        ));
        let over = (0..MAX_CANDIDATES + 1)
            .map(|i| known(&format!("a{i}")))
            .collect();
        assert_eq!(
            refresh(&mut |_, _, _| panic!("capacity bound"), over)
                .unwrap()
                .len(),
            MAX_CANDIDATES + 1
        );
        assert!(refresh(&mut |_, _, _| panic!("empty directory"), vec![])
            .unwrap()
            .is_empty());
        assert!(refresh(
            &mut |_, _, _| panic!("duplicate authorization"),
            vec![known("a"), known("a")]
        )
        .is_err());
    }
    #[test]
    fn exact_target_accepts_legacy_shape_but_refuses_explicit_conflicts() {
        let a = known("a");
        assert!(target_matches(&json!({"id":"a","cwd":"/fixture"}), &a));
        assert!(target_matches(&row("a", None, 1), &a));
        for (k, v) in [
            ("id", json!("b")),
            ("cwd", json!("/wrong")),
            ("source", json!("cli")),
            ("originator", json!("other")),
            ("ephemeral", json!(true)),
            ("parentThreadId", json!("p")),
            ("attachedToThreadId", json!("p")),
            ("threadSource", json!("subagent")),
        ] {
            let mut x = row("a", None, 1);
            x[k] = v;
            assert!(!target_matches(&x, &a), "{k}");
        }
    }
}
