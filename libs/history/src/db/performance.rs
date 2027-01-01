//! Read assignments and publications from the same read-only snapshot.
use super::{Db, VERSION_COLS, Version, version_from};
use anyhow::Result;
use rusqlite::params;

impl Db {
    /// Include posts with no samples so the report can show its actual coverage.
    /// Stream eligible versions without a cap on the number of parent posts.
    pub fn performance_posts(
        &self,
        platform: Option<&str>,
        account: Option<&str>,
        mut visit: impl FnMut(Version, Option<String>) -> Result<()>,
    ) -> Result<()> {
        let mut query = self.conn.prepare(&format!(
            "SELECT {VERSION_COLS}, insights FROM post_versions
             WHERE status IN ('sent','partly') AND sent_at IS NOT NULL
             AND (?1 IS NULL OR platform = ?1) AND (?2 IS NULL OR account = ?2)"
        ))?;
        let mut rows = query.query(params![platform, account])?;
        while let Some(row) = rows.next()? {
            let (_, version) = version_from(row)?;
            if version.social_ready {
                visit(version, row.get("insights")?)?;
            }
        }
        Ok(())
    }
}
