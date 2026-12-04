//! Task board persistence helpers — flatten/group between the in-memory
//! `BTreeMap<String, Vec<Task>>` and sqlite `TaskRow`s, plus `.git`
//! project discovery. Split out of `tasks.rs` to stay under the
//! 250-line file budget.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::sqlite::TaskRow;
use super::tasks::{Task, TaskStatus};

/// Flatten `project → tasks` into ordered sqlite rows.
pub(crate) fn rows_from(projects: &BTreeMap<String, Vec<Task>>) -> Vec<TaskRow> {
    let mut rows = Vec::new();
    for (project, tasks) in projects {
        for (ord, t) in tasks.iter().enumerate() {
            rows.push(TaskRow {
                id: t.id,
                project: project.clone(),
                title: t.title.clone(),
                status: t.status.label().to_string(),
                priority: t.priority,
                ord,
                notes: t.notes.clone(),
                due: t.due.clone(),
            });
        }
    }
    rows
}

/// Status from its sqlite label.
fn status_from_label(s: &str) -> TaskStatus {
    match s {
        "doing" => TaskStatus::Doing,
        "done" => TaskStatus::Done,
        _ => TaskStatus::Todo,
    }
}

/// Group ordered sqlite rows back into `project → tasks`.
pub(crate) fn group_rows(rows: Vec<TaskRow>) -> BTreeMap<String, Vec<Task>> {
    let mut projects: BTreeMap<String, Vec<Task>> = BTreeMap::new();
    for r in rows {
        projects.entry(r.project).or_default().push(Task {
            id: r.id,
            title: r.title,
            status: status_from_label(&r.status),
            priority: r.priority,
            notes: r.notes.clone(),
            due: r.due.clone(),
        });
    }
    projects
}

/// Discover projects: `root` itself + immediate subdirs containing `.git`.
pub(crate) fn discover_projects(root: &Path) -> Vec<(String, PathBuf)> {
    let mut out = vec![("_global".to_string(), PathBuf::new())];
    // nearest ancestor with .git
    let mut dir = Some(root);
    while let Some(d) = dir {
        if d.join(".git").exists() {
            let name = d
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "root".into());
            out.push((name, d.to_path_buf()));
            break;
        }
        dir = d.parent();
    }
    if root.join(".git").exists() {
        let name = root
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "root".into());
        out.push((name, root.to_path_buf()));
    }
    if let Ok(rd) = std::fs::read_dir(root) {
        for e in rd.filter_map(std::result::Result::ok) {
            let p = e.path();
            if p.is_dir() && p.join(".git").exists() {
                if let Some(name) = p.file_name().map(|n| n.to_string_lossy().into_owned()) {
                    out.push((name, p));
                }
            }
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}
