//! GitHub tab — gh CLI backed: PRs / Issues / Notifications sub-tabs.
//! Rendering lives in `github_render.rs`.

use ratatui_ui::toast::ToastLevel;

use super::app::{FilesTuiApp, View};

/// GitHub sub-tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GhTab {
    /// Open pull requests.
    Prs,
    /// Open issues.
    Issues,
    /// Notifications across repos.
    Notifs,
    /// Workflow runs (actions).
    Actions,
    /// Releases.
    Releases,
    /// Recent commits.
    Commits,
    /// Repo overview (stars/forks/lang/desc).
    Repo,
}

impl GhTab {
    /// All sub-tabs in order.
    pub const ALL: [GhTab; 7] = [
        GhTab::Prs,
        GhTab::Issues,
        GhTab::Notifs,
        GhTab::Actions,
        GhTab::Releases,
        GhTab::Commits,
        GhTab::Repo,
    ];
    /// Cycle forward/back.
    pub fn cycle(&mut self, dir: i32) {
        let i = Self::ALL.iter().position(|t| t == self).unwrap_or(0) as i32;
        *self = Self::ALL[(i + dir).rem_euclid(Self::ALL.len() as i32) as usize];
    }
}

/// One list row: `(number-or-repo, title, author, labels)`.
pub type GhRow = (u64, String, String, String);

impl FilesTuiApp {
    /// Ensure gh state is probed; refresh current sub-tab data.
    pub(crate) fn refresh_gh(&mut self) {
        if !self.gh_probed {
            self.gh.probe(self.uc.cwd());
            self.gh_probed = true;
        }
        let dir = self.uc.cwd().to_path_buf();
        let idx = GhTab::ALL
            .iter()
            .position(|t| *t == self.gh_tab)
            .unwrap_or(0);
        self.gh_rows = self.gh.rows(idx, &dir);
        if self.gh_sel >= self.gh_rows.len() {
            self.gh_sel = self.gh_rows.len().saturating_sub(1);
        }
    }

    /// GitHub tab keys (Normal mode).
    pub(crate) fn gh_key(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::KeyCode;
        let len = self.gh_rows.len();
        match key.code {
            KeyCode::Left => {
                self.gh_tab.cycle(-1);
                self.refresh_gh();
            }
            KeyCode::Right => {
                self.gh_tab.cycle(1);
                self.refresh_gh();
            }
            KeyCode::Char('1') | KeyCode::Char('p') => {
                self.gh_tab = GhTab::Prs;
                self.refresh_gh();
            }
            KeyCode::Char('2') | KeyCode::Char('i') => {
                self.gh_tab = GhTab::Issues;
                self.refresh_gh();
            }
            KeyCode::Char('3') | KeyCode::Char('n') => {
                self.gh_tab = GhTab::Notifs;
                self.refresh_gh();
            }
            KeyCode::Char('4') | KeyCode::Char('a') => {
                self.gh_tab = GhTab::Actions;
                self.refresh_gh();
            }
            KeyCode::Char('5') | KeyCode::Char('r') => {
                self.gh_tab = GhTab::Releases;
                self.refresh_gh();
            }
            KeyCode::Char('6') | KeyCode::Char('c') => {
                self.gh_tab = GhTab::Commits;
                self.refresh_gh();
            }
            KeyCode::Char('7') | KeyCode::Char('v') => {
                self.gh_tab = GhTab::Repo;
                self.refresh_gh();
            }
            KeyCode::Tab => {
                self.gh_tab.cycle(1);
                self.refresh_gh();
            }
            KeyCode::BackTab => {
                self.gh_tab.cycle(-1);
                self.refresh_gh();
            }
            KeyCode::Char('j') | KeyCode::Down => {
                if self.gh_sel + 1 >= len && len > 0 {
                    self.gh_focus = 0;
                } else {
                    self.gh_sel = (self.gh_sel + 1).min(len.saturating_sub(1));
                }
            }
            KeyCode::Char('k') | KeyCode::Up => {
                if self.gh_sel == 0 {
                    self.gh_focus = 0;
                } else {
                    self.gh_sel -= 1;
                }
            }
            KeyCode::Char('g') => self.gh_sel = 0,
            KeyCode::Char('G') => self.gh_sel = len.saturating_sub(1),
            KeyCode::Enter => self.gh_open_selected(),
            KeyCode::Char('R') => {
                self.gh_probed = false;
                self.refresh_gh();
            }
            KeyCode::Char('t') | KeyCode::Esc => self.view = View::Files,
            _ => {}
        }
    }

    /// Open selected PR/issue in browser via `gh ... --web`.
    fn gh_open_selected(&mut self) {
        let Some((num, _, _, _)) = self.gh_rows.get(self.gh_sel) else {
            return;
        };
        if *num == 0 {
            return; // notifications have no number
        }
        let kind = match self.gh_tab {
            GhTab::Prs => "pr",
            GhTab::Issues => "issue",
            _ => return,
        };
        let dir = self.uc.cwd().to_path_buf();
        match self.gh.open_web(&dir, kind, *num) {
            Ok(()) => self.toast("Opened in browser", ToastLevel::Success),
            Err(e) => self.toast(e.to_string(), ToastLevel::Error),
        }
    }
}
