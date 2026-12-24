//! The directory is read-only, provenance-bound fixture metadata. Display labels
//! and project names are never accepted as target IDs. Keep both historical
//! fixture IDs verbatim so a saved v6 task is not silently retargeted.
use crate::{Epoch, Result, Runtime};
#[derive(serde::Serialize, Clone, Copy, Debug)]
pub struct Conversation {
    pub id: &'static str,
    pub project_id: &'static str,
    pub project: &'static str,
    pub title: &'static str,
    pub last_active: i64,
    pub short_id: &'static str,
}
const ROWS: [Conversation; 4] = [
    Conversation {
        id: "演示对话-A",
        project_id: "demo-research",
        project: "商品调研",
        title: "方案复核",
        last_active: 1_700_000_200,
        short_id: "A",
    },
    Conversation {
        id: "演示对话-B",
        project_id: "demo-engineering",
        project: "本地工具",
        title: "方案复核",
        last_active: 1_700_000_500,
        short_id: "B",
    },
    Conversation {
        id: "fixture-thread-03",
        project_id: "demo-research",
        project: "商品调研",
        title: "方案复核",
        last_active: 1_700_000_400,
        short_id: "03",
    },
    Conversation {
        id: "fixture-thread-04",
        project_id: "demo-engineering",
        project: "本地工具",
        title: "回归清单",
        last_active: 1_700_000_300,
        short_id: "04",
    },
];
pub(crate) fn fixture_target(id: &str) -> Option<&'static Conversation> {
    ROWS.iter().find(|r| r.id == id)
}
impl Runtime {
    pub fn fixture_directory(&self, e: &Epoch) -> Result<Vec<Conversation>> {
        self.require_fixture(e)?;
        let mut v = ROWS.to_vec();
        v.sort_by_key(|r| (std::cmp::Reverse(r.last_active), r.id));
        Ok(v)
    }
}
