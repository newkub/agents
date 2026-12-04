//! Settings rendering — right-panel detail lines per sidebar category.
//! Split from `settings_render.rs`.

use ratatui::style::Style;
use ratatui::text::{Line, Span};

use super::app::FilesTuiApp;
use super::settings::{cat_keys, SIDEBAR};
use super::theme::selection_bg;

impl FilesTuiApp {
    /// Right-panel body lines for sidebar category `idx`.
    /// `sb_focus` = sidebar panel focused (suppresses row highlight).
    pub(crate) fn settings_info_lines(&self, idx: usize, sb_focus: bool) -> Vec<Line<'static>> {
        let mut lines = vec![];
        match SIDEBAR[idx].2 {
            0..=4 => {
                let rows = self.settings.rows();
                for (i, key) in cat_keys(idx).iter().enumerate() {
                    let Some((_, label, val)) = rows.iter().find(|(k, _, _)| k == key) else {
                        continue;
                    };
                    let sel = i == self.setting_sel && !sb_focus;
                    let style = if sel {
                        Style::new().bg(selection_bg())
                    } else {
                        self.theme.fg_style()
                    };
                    lines.push(Line::from(vec![
                        Span::styled(if sel { "● " } else { "  " }, self.theme.primary_style()),
                        Span::styled(format!("{label:<38}"), style),
                        Span::styled(format!("{val:>8}"), self.theme.info_style()),
                    ]));
                }
            }
            5 => {
                for l in [
                    "Ctrl+K / Ctrl+P / :  command palette",
                    "1-9 / <tab><sub>    switch tab / sub-tab",
                    "Tab                cycle sub-tab / settings panel",
                    "?                  help overlay",
                    "q                  quit",
                ] {
                    lines.push(Line::styled(format!("  {l}"), self.theme.fg_style()));
                }
            }
            6 => {
                let tui = crate::application::paths::tui_dir(self.uc.cwd());
                for p in [
                    ".tui/settings.json",
                    ".tui/agents.json",
                    ".tui/tasks.json",
                    ".tui/notes/*.md",
                ] {
                    let fp = tui.join(p.trim_start_matches(".tui/"));
                    let exists = fp.exists() || p.contains('*');
                    lines.push(Line::from(vec![
                        Span::styled(format!("  {p:<28}"), self.theme.fg_style()),
                        Span::styled(
                            if exists { "exists" } else { "—" },
                            if exists {
                                self.theme.success_style()
                            } else {
                                self.theme.muted_style()
                            },
                        ),
                    ]));
                }
                lines.push(Line::raw(""));
                lines.push(Line::styled(
                    format!("  cwd: {}", self.uc.cwd().display()),
                    self.theme.muted_style(),
                ));
            }
            8 => {
                // GitHub — gh CLI probe status + cached row counts.
                lines.push(Line::styled("backend", self.theme.muted_style()));
                lines.push(Line::styled("  gh CLI", self.theme.fg_style()));
                lines.push(Line::raw(""));
                lines.push(Line::styled("status", self.theme.muted_style()));
                lines.push(Line::styled(
                    format!("  {}", self.gh.status()),
                    self.theme.info_style(),
                ));
                lines.push(Line::styled(
                    format!("  {} cached row(s)", self.gh_rows.len()),
                    self.theme.muted_style(),
                ));
                lines.push(Line::raw(""));
                lines.push(Line::styled(
                    "tabs: PRs · Issues · Notifs · Actions · Releases · Commits · Repo",
                    self.theme.muted_style(),
                ));
            }
            9 => {
                // Notes — store location + cached listing size.
                let dir = crate::application::paths::tui_dir(self.uc.cwd());
                lines.push(Line::styled("store", self.theme.muted_style()));
                lines.push(Line::styled(
                    format!("  {}", dir.join("notes").display()),
                    self.theme.fg_style(),
                ));
                lines.push(Line::raw(""));
                lines.push(Line::styled(
                    format!("  {} note(s) cached", self.notes_cache.len()),
                    self.theme.muted_style(),
                ));
            }
            10 => {
                // Tools — scanner status + discovered tool count.
                lines.push(Line::styled("scanner", self.theme.muted_style()));
                lines.push(Line::styled(
                    if self.tools_rx.is_some() {
                        "  scanning…"
                    } else {
                        "  idle (rescan with R)"
                    },
                    self.theme.info_style(),
                ));
                lines.push(Line::raw(""));
                lines.push(Line::styled(
                    format!("  {} tool(s) found", self.tools.list().len()),
                    self.theme.muted_style(),
                ));
                lines.push(Line::styled(
                    format!("  {}", self.tools.status()),
                    self.theme.info_style(),
                ));
                if !self.tool_status.is_empty() {
                    lines.push(Line::styled(
                        format!("  {}", self.tool_status),
                        self.theme.muted_style(),
                    ));
                }
            }
            11 => {
                // Help & Usage — keymap summary + real `<exe> --help` output.
                for l in [
                    "1-6 tabs · Ctrl+←/→ cycle · Tab sub-tabs",
                    "Files: j/k move · Enter preview×2 open · a send-to-AI",
                    "Agents: ,/. files|sessions · -/= info|tasks · Tab panel",
                    "Agents chat: i type · @ mention · # tasks · Ctrl+P pick file",
                    "Git: 21-26 sub-tabs · space stage · c commit · P push",
                    "Palette: Ctrl+K/Ctrl+P/: · \\ content search",
                    "",
                    "── tui --help ──",
                ] {
                    lines.push(Line::styled(format!("  {l}"), self.theme.fg_style()));
                }
                if let Some(help) = self.help_cache.get("cli") {
                    for l in help.lines().take(30) {
                        lines.push(Line::styled(format!("  {l}"), self.theme.muted_style()));
                    }
                } else {
                    lines.push(Line::styled(
                        "  (loading --help…)",
                        self.theme.muted_style(),
                    ));
                }
            }
            12 => {
                // Config — every persisted setting, raw key = value.
                for (key, label, val) in self.settings.rows() {
                    lines.push(Line::from(vec![
                        Span::styled(format!("  {key:<28}"), self.theme.fg_style()),
                        Span::styled(format!("{val:>10}"), self.theme.info_style()),
                        Span::styled(format!("  ({label})"), self.theme.muted_style()),
                    ]));
                }
            }
            13 => {
                // Info — live status that used to live in the footer.
                let visible = self.uc.visible().len();
                let total = self.uc.entries().len();
                lines.push(Line::styled("session", self.theme.muted_style()));
                lines.push(Line::styled(
                    format!("  cwd      {}", self.uc.cwd().display()),
                    self.theme.fg_style(),
                ));
                lines.push(Line::styled(
                    format!("  files    {total} ({visible} shown)"),
                    self.theme.fg_style(),
                ));
                lines.push(Line::styled(
                    format!(
                        "  sort     {}",
                        super::meta::sort_label(self.uc.sort().by, self.uc.sort().order)
                    ),
                    self.theme.fg_style(),
                ));
                lines.push(Line::raw(""));
                lines.push(Line::styled("git", self.theme.muted_style()));
                lines.push(Line::styled(
                    format!(
                        "  {} · {} change(s){}",
                        if self.git_branch.is_empty() {
                            "—".to_string()
                        } else {
                            self.git_branch.clone()
                        },
                        self.git_changes,
                        if self.git_error.is_empty() {
                            String::new()
                        } else {
                            format!(" · {}", self.git_error)
                        }
                    ),
                    self.theme.info_style(),
                ));
                lines.push(Line::raw(""));
                lines.push(Line::styled("agents", self.theme.muted_style()));
                lines.push(Line::styled(
                    format!("  {}", self.agents.status),
                    self.theme.info_style(),
                ));
                lines.push(Line::styled(
                    format!(
                        "  {} session(s) · ⚑{} approval(s)",
                        self.agents.sessions().len(),
                        self.agent_approvals.len()
                    ),
                    self.theme.muted_style(),
                ));
                lines.push(Line::raw(""));
                lines.push(Line::styled("app", self.theme.muted_style()));
                lines.push(Line::styled(
                    format!("  view {:?} · mode {:?}", self.view, self.mode),
                    self.theme.muted_style(),
                ));
            }
            _ => {
                lines.extend(self.debug_lines());
            }
        }
        lines
    }
}
