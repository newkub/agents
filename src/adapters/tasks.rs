//! Task board — ClickUp-lite: projects linked to `.git` dirs, tasks with
//! todo/doing/done status, list + kanban views. Persisted in the
//! `.tui/tui.db` `tasks` table (legacy `.tui/tasks.json` kept as
//! fallback/import source).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::sqlite::SqliteDb;
use super::tasks_store::{discover_projects, group_rows, rows_from};

/// Task lifecycle status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskStatus {
    /// Not started.
    Todo,
    /// In progress.
    Doing,
    /// Done.
    Done,
}

impl TaskStatus {
    /// Next status in the cycle.
    #[must_use]
    pub fn next(self) -> Self {
        match self {
            Self::Todo => Self::Doing,
            Self::Doing => Self::Done,
            Self::Done => Self::Todo,
        }
    }

    /// Column label.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Todo => "todo",
            Self::Doing => "doing",
            Self::Done => "done",
        }
    }
}

/// One task.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    /// Stable id (unix secs + counter-ish).
    pub id: u64,
    /// Task title.
    pub title: String,
    /// Status.
    pub status: TaskStatus,
    /// Priority 0=low 1=med 2=high.
    #[serde(default)]
    pub priority: u8,
    /// Optional notes/description.
    #[serde(default)]
    pub notes: String,
    /// Due date `YYYY-MM-DD` (empty = none).
    #[serde(default)]
    pub due: String,
}

/// Board state: project name → tasks, plus UI selections.
#[derive(Debug, Default)]
pub struct TaskBoard {
    /// project dir name → tasks.
    pub projects: BTreeMap<String, Vec<Task>>,
    /// Discovered project dirs (name → path).
    pub dirs: Vec<(String, PathBuf)>,
    /// Selected project index.
    pub proj_sel: usize,
    /// Selected task index (within project).
    pub task_sel: usize,
    /// `v` toggles list ↔ kanban.
    pub kanban: bool,
    store: PathBuf,
    db: Option<SqliteDb>,
    pub(crate) next_id: u64,
}

impl TaskBoard {
    /// Load board + discover `.git` projects under `root`. Tasks come
    /// from `tui.db`; legacy `tasks.json` is imported when the table is
    /// empty and used as fallback when sqlite is unavailable.
    #[must_use]
    pub fn load(root: &Path) -> Self {
        let dir = crate::application::paths::tui_dir(root);
        let store = dir.join("tasks.json");
        let db = SqliteDb::open(&dir);
        let mut board = Self {
            store,
            db,
            ..Self::default()
        };
        board.dirs = discover_projects(root);
        let rows = board
            .db
            .as_ref()
            .and_then(|d| d.tasks_all().ok())
            .unwrap_or_default();
        if !rows.is_empty() {
            board.projects = group_rows(rows);
        } else {
            // Fallback + one-time migration from legacy JSON.
            if let Ok(text) = std::fs::read_to_string(&board.store) {
                #[derive(Deserialize)]
                struct File {
                    projects: BTreeMap<String, Vec<Task>>,
                }
                if let Ok(f) = serde_json::from_str::<File>(&text) {
                    board.projects = f.projects;
                }
            }
            if let Some(d) = &board.db {
                if !board.projects.is_empty() {
                    let _ = d.tasks_replace_all(&rows_from(&board.projects));
                }
            }
        }
        board.next_id = now();
        board
    }

    /// Tasks of the selected project.
    #[must_use]
    pub fn current(&self) -> Option<(&str, &[Task])> {
        let (name, _) = self.dirs.get(self.proj_sel)?;
        self.projects
            .get(name)
            .map(|v| (name.as_str(), v.as_slice()))
    }

    /// Move project selection.
    pub fn move_proj(&mut self, delta: isize) {
        let n = self.dirs.len();
        if n == 0 {
            return;
        }
        self.proj_sel = (self.proj_sel as isize + delta).rem_euclid(n as isize) as usize;
        self.task_sel = 0;
    }

    /// Selected task's notes.
    pub fn selected_note(&self) -> Option<String> {
        let tasks = self
            .projects
            .get(self.dirs.get(self.proj_sel)?.0.as_str())?;
        tasks.get(self.task_sel).map(|t| t.notes.clone())
    }

    /// Selected task's due date.
    pub fn selected_due(&self) -> Option<String> {
        let tasks = self
            .projects
            .get(self.dirs.get(self.proj_sel)?.0.as_str())?;
        tasks.get(self.task_sel).map(|t| t.due.clone())
    }

    /// Set the selected task's due date.
    pub fn set_due(&mut self, due: &str) {
        let Some((name, _)) = self.dirs.get(self.proj_sel).cloned() else {
            return;
        };
        if let Some(t) = self
            .projects
            .get_mut(&name)
            .and_then(|v| v.get_mut(self.task_sel))
        {
            t.due = due.to_string();
            self.save();
        }
    }

    /// Is the task overdue? (due < today, status != done)
    pub fn selected_overdue(&self) -> bool {
        let Some(t) = self
            .projects
            .get(
                self.dirs
                    .get(self.proj_sel)
                    .map(|d| d.0.as_str())
                    .unwrap_or(""),
            )
            .and_then(|v| v.get(self.task_sel))
        else {
            return false;
        };
        if t.due.is_empty() || t.status == TaskStatus::Done {
            return false;
        }
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        t.due < today
    }

    /// Set the selected task's notes.
    pub fn set_note(&mut self, note: &str) {
        let Some((name, _)) = self.dirs.get(self.proj_sel).cloned() else {
            return;
        };
        if let Some(t) = self
            .projects
            .get_mut(&name)
            .and_then(|v| v.get_mut(self.task_sel))
        {
            t.notes = note.to_string();
            self.save();
        }
    }

    pub(crate) fn save(&self) {
        if let Some(db) = &self.db {
            let _ = db.tasks_replace_all(&rows_from(&self.projects));
            return;
        }
        if let Some(parent) = self.store.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        #[derive(Serialize)]
        struct File<'a> {
            projects: &'a BTreeMap<String, Vec<Task>>,
        }
        if let Ok(json) = serde_json::to_string_pretty(&File {
            projects: &self.projects,
        }) {
            let _ = std::fs::write(&self.store, json);
        }
    }
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
