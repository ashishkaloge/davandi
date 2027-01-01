//! Read the actual queue, including reservations beyond the dashboard's list limit.
use super::{Db, Result, Status, params};

pub struct PlanningItem {
    pub post_id: i64,
    pub version_id: i64,
    pub status: Status,
    pub text: String,
    pub at: Option<String>,
}

impl Db {
    pub fn planning_items(
        &self,
        platform: &str,
        account: &str,
        since: i64,
        chosen: &[i64],
    ) -> Result<Vec<PlanningItem>> {
        let mut query = self.conn.prepare(
            "SELECT v.post_id, v.id, v.status, v.body, coalesce(v.sent_at,v.due_at)
             FROM post_versions v JOIN posts p ON v.post_id = p.id
             WHERE v.platform = ?1 AND v.account = ?2 AND (
                v.status IN ('waiting','scheduled','sending')
                OR v.id IN (SELECT value FROM json_each(?4))
                OR (v.status IN ('sent','partly','failed','draft')
                    AND unixepoch(coalesce(v.sent_at,v.due_at,p.updated_at)) >= ?3)
             )
             ORDER BY coalesce(v.sent_at,v.due_at,p.updated_at) DESC, v.id DESC",
        )?;
        let rows = query.query_map(
            params![platform, account, since, serde_json::to_string(chosen)?],
            |r| {
                Ok(PlanningItem {
                    post_id: r.get(0)?,
                    version_id: r.get(1)?,
                    status: Status::from_name(&r.get::<_, String>(2)?),
                    text: r.get(3)?,
                    at: r.get(4)?,
                })
            },
        )?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}
