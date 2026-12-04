//! Palette action executor — runs the selected `PaletteAction`.
//! Split from `palette.rs`.

use super::app::{FilesTuiApp, Mode, View};
use super::palette::PaletteAction;

impl FilesTuiApp {
    pub(crate) fn run_palette_action(&mut self, action: PaletteAction) {
        match action {
            PaletteAction::Tab(i) => {
                const V: [View; 7] = [
                    View::Files,
                    View::Git,
                    View::Agents,
                    View::Tasks,
                    View::GitHub,
                    View::Tools,
                    View::Settings,
                ];
                self.view = V[i];
                if self.view == View::GitHub {
                    self.refresh_gh();
                }
                if self.view == View::Tools {
                    self.ensure_tools_scan();
                }
            }
            PaletteAction::ToggleGit => self.toggle_view(),
            PaletteAction::Yank => self.uc.yank(false),
            PaletteAction::Paste => self.paste(),
            PaletteAction::Rename => {
                self.mode = Mode::Rename;
                self.input.clear();
            }
            PaletteAction::NewFile => {
                self.mode = Mode::New(false);
                self.input.clear();
            }
            PaletteAction::NewDir => {
                self.mode = Mode::New(true);
                self.input.clear();
            }
            PaletteAction::Delete => self.mode = Mode::ConfirmDelete,
            PaletteAction::Open => self.open_selected(),
            PaletteAction::CopyPath => self.copy_path(),
            PaletteAction::Filter => {
                self.mode = Mode::Filter;
                self.input = self.uc.filter().to_string();
            }
            PaletteAction::GitStage => {
                self.view = View::Git;
                self.refresh_git();
                self.git_toggle_stage();
            }
            PaletteAction::GitCommit => {
                self.view = View::Git;
                self.git_tab = super::app::GitTab::Commit;
                self.mode = Mode::GitCommit;
                self.input.clear();
            }
            PaletteAction::GitPush => {
                self.view = View::Git;
                self.git_push();
            }
            PaletteAction::GitRefresh => {
                self.view = View::Git;
                self.refresh_git();
            }
            PaletteAction::AgentNew => {
                self.view = View::Agents;
                self.agents
                    .create(&format!("session-{}", self.agents.len() + 1), self.uc.cwd());
            }
            PaletteAction::AgentChat => {
                self.view = View::Agents;
                self.mode = Mode::AgentChat;
                self.input.clear();
            }
            PaletteAction::TaskNew => {
                self.view = View::Tasks;
                self.mode = Mode::TaskNew;
                self.input.clear();
            }
            PaletteAction::TaskKanban => {
                self.view = View::Tasks;
                self.tasks.kanban = !self.tasks.kanban;
            }
            PaletteAction::ToolRescan => {
                self.view = View::Tools;
                self.tools.rescan(self.uc.cwd());
            }
            PaletteAction::Ask => {
                self.mode = Mode::Ask;
                self.ask_input.clear();
            }
            PaletteAction::Accordion => self.accordion = !self.accordion,
            PaletteAction::PreviewEdit => self.toggle_edit(),
            PaletteAction::PreviewDiff => self.toggle_preview_diff(),
            PaletteAction::GitFetch => self.git_fetch(),
            PaletteAction::GitPull => self.git_pull(),
            PaletteAction::Help => {
                self.mode = Mode::Usage;
                self.usage_sel = 0;
                self.usage_scroll = 0;
            }
            PaletteAction::Quit => self.should_quit = true,
            PaletteAction::ContentSearch => self.open_content_search(),
        }
    }
}
