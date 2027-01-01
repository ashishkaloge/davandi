//! A user's history and posts live in one file that nobody can repair from afar, so a file from
//! every earlier version has to open with all of its rows.
use super::{Connection, Db, MIGRATIONS, version};
use rusqlite::types::Value;

/// An empty file as the version with this many steps left it.
fn file_from(steps: usize) -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    for sql in &MIGRATIONS[..steps] {
        conn.execute_batch(sql).unwrap();
    }
    conn.pragma_update(None, "user_version", steps as i64)
        .unwrap();
    conn
}

/// Puts two rows into every table, and returns what each table held with the query that reads it.
/// The numbers in a row are its own, so it always finds the one that it belongs to. The second row
/// leaves out whatever may be missing.
fn fill(conn: &Connection) -> Vec<(String, Vec<Vec<Value>>)> {
    let names: Vec<String> = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY rowid")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    for table in &names {
        let columns: Vec<(String, String, bool)> = conn
            .prepare("SELECT name, type, \"notnull\" OR pk > 0 FROM pragma_table_info(?1)")
            .unwrap()
            .query_map([table], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        for row in 1..=2 {
            let values: Vec<String> = columns
                .iter()
                .map(|(name, kind, needed)| match kind.as_str() {
                    _ if row == 2 && !needed => "NULL".into(),
                    "INTEGER" => row.to_string(),
                    _ if name == "status" => "'sent'".into(),
                    _ => format!("'{table} {name} {row}'"),
                })
                .collect();
            let values = values.join(", ");
            conn.execute_batch(&format!("INSERT INTO {table} VALUES ({values})"))
                .unwrap();
        }
    }
    names
        .iter()
        .map(|table| {
            let columns: Vec<String> = conn
                .prepare("SELECT name FROM pragma_table_info(?1)")
                .unwrap()
                .query_map([table], |r| r.get(0))
                .unwrap()
                .collect::<Result<_, _>>()
                .unwrap();
            let read = format!("SELECT {} FROM {table}", columns.join(", "));
            let held = rows(conn, &read);
            (read, held)
        })
        .collect()
}

fn rows(conn: &Connection, read: &str) -> Vec<Vec<Value>> {
    let mut query = conn.prepare(read).unwrap();
    let width = query.column_count();
    query
        .query_map([], |r| (0..width).map(|i| r.get(i)).collect())
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

#[test]
fn a_file_from_every_earlier_version_keeps_its_rows() {
    for steps in 1..MIGRATIONS.len() {
        let old = file_from(steps);
        let before = fill(&old);
        let db = Db::ready(old).unwrap();
        assert_eq!(version(&db.conn).unwrap(), MIGRATIONS.len());
        for (read, held) in before {
            assert_eq!(held.len(), 2, "version {steps}: {read}");
            assert_eq!(rows(&db.conn, &read), held, "version {steps}: {read}");
        }
    }
}

#[test]
fn a_post_planned_in_an_old_version_waits_for_a_new_yes() {
    let old = file_from(3);
    old.execute_batch(
        "INSERT INTO posts (id, created_at, updated_at) VALUES (1, '2026-12-01', '2026-12-01');
         INSERT INTO post_versions
           (post_id, platform, format, title, body, comments, repo, tag, status, due_at, approved, sent_at)
         VALUES
           (1, 'x', 'post', '', 'Planned', '[]', '', '', 'scheduled', '2026-12-02', 1, NULL),
           (1, 'threads', 'post', '', 'Stopped halfway', '[]', '', '', 'sending', '2026-12-02', 1, '2026-12-02'),
           (1, 'bluesky', 'post', '', 'Out', '[]', '', '', 'sent', '2026-12-02', 1, '2026-12-02');",
    )
    .unwrap();
    let db = Db::ready(old).unwrap();
    let state = |body: &str| -> (String, bool) {
        db.conn
            .query_row(
                "SELECT status, approved FROM post_versions WHERE body = ?1",
                [body],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap()
    };
    assert_eq!(state("Planned"), ("waiting".into(), false));
    assert_eq!(state("Stopped halfway"), ("partly".into(), true));
    assert_eq!(state("Out"), ("sent".into(), true));
}
