//! Shared SQLite state store — `<tui_dir>/tui.db`.
//!
//! One database backs all persistent state: `settings` (key→value),
//! `tasks` (task board rows) and `agents` (sessions as JSON blobs).
//! Adapters keep their in-memory structs/APIs; this module owns all SQL.
//! When `SqliteDb::open` fails (missing sqlite, read-only dir, …) callers
//! fall back to the legacy `.tui/*.json` files, which are kept as backup
//! and imported into sqlite on first open when the tables are empty.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection};

/// One `tasks` row (project name, title, status label, priority, order).
#[derive(Debug, Clone)]
pub struct TaskRow {
    /// Task id.
    pub id: u64,
    /// Project dir name (e.g. `_global`).
    pub project: String,
    /// Title.
    pub title: String,
    /// Status label (`todo`/`doing`/`done`).
    pub status: String,
    /// Priority 0–2.
    pub priority: u8,
    /// Order within the project.
    pub ord: usize,
    /// Optional notes/description.
    pub notes: String,
    /// Due date `YYYY-MM-DD` (empty = none).
    pub due: String,
}

/// One `agents` row — whole session serialized as a JSON blob.
#[derive(Debug, Clone)]
pub struct AgentRow {
    /// Session name / zeroclaw alias (primary key).
    pub name: String,
    /// `AgentSession` JSON.
    pub data: String,
    /// Order in the session list.
    pub ord: usize,
}

/// Handle to the shared state database.
pub struct SqliteDb {
    conn: Connection,
    /// Path to `tui.db` (for the debug tab / diagnostics).
    pub path: PathBuf,
}

impl std::fmt::Debug for SqliteDb {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SqliteDb")
            .field("path", &self.path)
            .finish()
    }
}

impl SqliteDb {
    /// Open `<dir>/tui.db`, creating the dir + schema. `None` when sqlite
    /// is unavailable — callers then use the legacy JSON files.
    #[must_use]
    pub fn open(dir: &Path) -> Option<Self> {
        std::fs::create_dir_all(dir).ok()?;
        let path = dir.join("tui.db");
        let conn = Connection::open(&path).ok()?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS settings(
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS tasks(
                id INTEGER PRIMARY KEY,
                project TEXT NOT NULL,
                title TEXT NOT NULL,
                status TEXT NOT NULL,
                priority INTEGER NOT NULL DEFAULT 1,
                ord INTEGER NOT NULL DEFAULT 0
             );
             CREATE INDEX IF NOT EXISTS idx_tasks_project ON tasks(project, ord);
             ALTER TABLE tasks ADD COLUMN notes TEXT NOT NULL DEFAULT '';
             ALTER TABLE tasks ADD COLUMN due TEXT NOT NULL DEFAULT '';
             CREATE TABLE IF NOT EXISTS agents(
                name TEXT PRIMARY KEY,
                data TEXT NOT NULL,
                ord INTEGER NOT NULL DEFAULT 0
             );",
        )
        .ok()?;
        Some(Self { conn, path })
    }

    /// All settings as key→value.
    pub fn settings_all(&self) -> rusqlite::Result<BTreeMap<String, String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT key, value FROM settings ORDER BY key")?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let mut map = BTreeMap::new();
        for row in rows {
            let (k, v): (String, String) = row?;
            map.insert(k, v);
        }
        Ok(map)
    }

    /// Replace the whole settings table (small map — full rewrite is fine).
    pub fn settings_replace_all(&self, map: &BTreeMap<String, String>) -> rusqlite::Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("DELETE FROM settings", [])?;
        {
            let mut stmt =
                tx.prepare("INSERT OR REPLACE INTO settings(key, value) VALUES(?1, ?2)")?;
            for (k, v) in map {
                stmt.execute(params![k, v])?;
            }
        }
        tx.commit()
    }

    /// All task rows ordered by project + position.
    pub fn tasks_all(&self) -> rusqlite::Result<Vec<TaskRow>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, project, title, status, priority, ord
             FROM tasks ORDER BY project, ord, id",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(TaskRow {
                id: r.get::<_, i64>(0)? as u64,
                project: r.get(1)?,
                title: r.get(2)?,
                status: r.get(3)?,
                priority: r.get::<_, i64>(4)? as u8,
                ord: r.get::<_, i64>(5)? as usize,
                notes: r.get::<_, String>(6)?,
                due: r.get::<_, String>(7)?,
            })
        })?;
        rows.collect()
    }

    /// Replace the whole tasks table.
    pub fn tasks_replace_all(&self, rows: &[TaskRow]) -> rusqlite::Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("DELETE FROM tasks", [])?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO tasks(id, project, title, status, priority, ord, notes, due)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )?;
            for r in rows {
                stmt.execute(params![
                    r.id as i64,
                    r.project,
                    r.title,
                    r.status,
                    r.priority as i64,
                    r.ord as i64,
                    r.notes,
                    r.due
                ])?;
            }
        }
        tx.commit()
    }

    /// All agent sessions ordered by position.
    pub fn agents_all(&self) -> rusqlite::Result<Vec<AgentRow>> {
        let mut stmt = self
            .conn
            .prepare("SELECT name, data, ord FROM agents ORDER BY ord, name")?;
        let rows = stmt.query_map([], |r| {
            Ok(AgentRow {
                name: r.get(0)?,
                data: r.get(1)?,
                ord: r.get::<_, i64>(2)? as usize,
            })
        })?;
        rows.collect()
    }

    /// Replace the whole agents table.
    pub fn agents_replace_all(&self, rows: &[AgentRow]) -> rusqlite::Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("DELETE FROM agents", [])?;
        {
            let mut stmt =
                tx.prepare("INSERT OR REPLACE INTO agents(name, data, ord) VALUES(?1, ?2, ?3)")?;
            for r in rows {
                stmt.execute(params![r.name, r.data, r.ord as i64])?;
            }
        }
        tx.commit()
    }
}
