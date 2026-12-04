//! Task board mutations — rename/priority/add/move/status/delete.
//! Split from `tasks.rs`.

use super::tasks::{Task, TaskBoard, TaskStatus};

impl TaskBoard {
    /// Rename the selected task's title.
    pub fn rename_sel(&mut self, title: &str) {
        let Ok(title) = crate::application::validate::title(title) else {
            return;
        };
        if let Some(list) = self.projects.get_mut(&self.dirs[self.proj_sel].0) {
            if let Some(t) = list.get_mut(self.task_sel) {
                t.title = title;
                self.save();
            }
        }
    }

    /// Cycle the selected task's priority (0→1→2→0).
    pub fn cycle_priority(&mut self) {
        let Some(name) = self.dirs.get(self.proj_sel).map(|(n, _)| n.clone()) else {
            return;
        };
        if let Some(tasks) = self.projects.get_mut(&name) {
            if let Some(t) = tasks.get_mut(self.task_sel) {
                t.priority = (t.priority + 1) % 3;
                self.save();
            }
        }
    }

    /// Add a task to the selected project; returns false when no project.
    pub fn add(&mut self, title: &str) -> bool {
        let Ok(title) = crate::application::validate::title(title) else {
            return false;
        };
        let Some((name, _)) = self.dirs.get(self.proj_sel).cloned() else {
            return false;
        };
        self.next_id += 1;
        self.projects.entry(name).or_default().push(Task {
            id: self.next_id,
            title,
            status: TaskStatus::Todo,
            priority: 1,
            notes: String::new(),
            due: String::new(),
        });
        self.save();
        true
    }

    /// Move the selected task one column left/right (kanban).
    pub fn move_col(&mut self, dir: i32) {
        let Some(name) = self.dirs.get(self.proj_sel).map(|(n, _)| n.clone()) else {
            return;
        };
        if let Some(tasks) = self.projects.get_mut(&name) {
            if let Some(t) = tasks.get_mut(self.task_sel) {
                let cur = t.status as i32;
                let next = (cur + dir).clamp(0, 2) as usize;
                t.status = match next {
                    0 => TaskStatus::Todo,
                    1 => TaskStatus::Doing,
                    _ => TaskStatus::Done,
                };
                self.save();
            }
        }
    }

    /// Cycle the selected task's status.
    pub fn cycle_status(&mut self) {
        let Some(name) = self.dirs.get(self.proj_sel).map(|(n, _)| n.clone()) else {
            return;
        };
        if let Some(tasks) = self.projects.get_mut(&name) {
            if let Some(t) = tasks.get_mut(self.task_sel) {
                t.status = t.status.next();
                self.save();
            }
        }
    }

    /// Delete the selected task.
    pub fn delete_sel(&mut self) {
        let Some(name) = self.dirs.get(self.proj_sel).map(|(n, _)| n.clone()) else {
            return;
        };
        if let Some(tasks) = self.projects.get_mut(&name) {
            if self.task_sel < tasks.len() {
                tasks.remove(self.task_sel);
                self.task_sel = self.task_sel.min(tasks.len().saturating_sub(1));
                self.save();
            }
        }
    }
}
