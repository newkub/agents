//! Git branch ops + background jobs — checkout/delete/restore (sync)
//! and push/fetch/pull on a worker thread (results via `git_job_rx`).

use ratatui_ui::toast::ToastLevel;

use super::app::FilesTuiApp;

impl FilesTuiApp {
    /// Run a long git op on a background thread.
    pub(crate) fn git_bg<F>(&mut self, label: &'static str, f: F)
    where
        F: Fn(
                &crate::application::git::GitUseCase<crate::adapters::git::GitAdapter>,
                &std::path::Path,
            ) -> crate::shared::kernel::Result<()>
            + Send
            + 'static,
    {
        if self.git_job_rx.is_some() {
            self.toast("git busy — wait for current op", ToastLevel::Warning);
            return;
        }
        let dir = self.git_dir.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let uc =
                crate::application::git::GitUseCase::new(crate::adapters::git::GitAdapter::new());
            let res = f(&uc, &dir).map_err(|e| e.to_string());
            let _ = tx.send((label.to_string(), res));
        });
        self.git_job_rx = Some(rx);
        self.toast(format!("{label}…"), ToastLevel::Info);
    }

    pub(crate) fn git_push(&mut self) {
        self.git_bg("push", |uc, dir| uc.push(dir));
    }

    pub(crate) fn git_fetch(&mut self) {
        self.git_bg("fetch", |uc, dir| uc.fetch(dir));
    }

    pub(crate) fn git_pull(&mut self) {
        self.git_bg("pull", |uc, dir| uc.pull(dir));
    }
    pub(crate) fn git_checkout_selected(&mut self) {
        let Some((name, is_head)) = self.git_branches.get(self.git_branch_sel).cloned() else {
            return;
        };
        if is_head {
            return;
        }
        let dir = self.git_dir.clone();
        match self.git.checkout(&dir, &name) {
            Ok(()) => {
                self.toast(format!("Switched to {name}"), ToastLevel::Success);
                self.refresh_git();
            }
            Err(e) => self.toast(e.to_string(), ToastLevel::Error),
        }
    }

    pub(crate) fn git_delete_branch_selected(&mut self) {
        let Some((name, is_head)) = self.git_branches.get(self.git_branch_sel).cloned() else {
            return;
        };
        if is_head || name == "main" || name == "master" {
            self.toast("Cannot delete current/main branch", ToastLevel::Warning);
            return;
        }
        let dir = self.git_dir.clone();
        match std::process::Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(["branch", "-d", &name])
            .output()
        {
            Ok(out) if out.status.success() => {
                self.toast(format!("Deleted {name}"), ToastLevel::Success);
                self.refresh_git();
            }
            Ok(out) => self.toast(
                String::from_utf8_lossy(&out.stderr).trim().to_string(),
                ToastLevel::Error,
            ),
            Err(e) => self.toast(e.to_string(), ToastLevel::Error),
        }
    }

    /// Restore (discard) worktree changes for the selected status entry.
    pub(crate) fn git_restore_selected(&mut self) {
        let Some(report) = &self.git_report else {
            return;
        };
        let Some(entry) = report.entries.get(self.git_sel) else {
            return;
        };
        let path = entry.path.clone();
        let dir = self.git_dir.clone();
        match self.git.restore(&dir, &path) {
            Ok(()) => {
                self.toast(format!("Restored {path}"), ToastLevel::Success);
                self.refresh_git();
            }
            Err(e) => self.toast(e.to_string(), ToastLevel::Error),
        }
    }
}
