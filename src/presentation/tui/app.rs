//! The `FilesTuiApp` — owns UI state and drives the event loop.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use ratatui_ui::toast::{Toast, ToastLevel};
use ratatui_ui::{Theme, ToastManager};

use crate::adapters::filesystem::FsAdapter;
use crate::adapters::git::GitAdapter;
use crate::adapters::lsp::LspManager;
use crate::adapters::preview::PreviewAdapter;
use crate::adapters::system::SystemAdapter;
use crate::application::git::GitUseCase;
use crate::application::ports::Preview;
use crate::application::tree::{DirTree, Row};
use crate::application::usecase::FilesUseCase;
use crate::domain::git::GitReport;

pub use super::state::{Focus, GitTab, Mode, PaneRects, View};

/// Concrete use-case type used by the app.
pub type UseCase = FilesUseCase<FsAdapter, PreviewAdapter, SystemAdapter>;

/// GitHub probe result + display rows channel payload.
type GhRxMsg = (
    crate::adapters::github::Gh,
    Vec<(u64, String, String, String)>,
);

/// Cached dependency scan keyed by project root.
type DepsCache = Option<(PathBuf, Vec<(String, String)>)>;

/// The file-manager application.
pub struct FilesTuiApp {
    pub(crate) uc: UseCase,
    pub(crate) tree: DirTree<FsAdapter>,
    pub(crate) tree_root: PathBuf,
    pub(crate) tree_rows: Vec<Row>,
    pub(crate) tree_sel: usize,
    pub(crate) focus: Focus,
    pub(crate) mode: Mode,
    pub(crate) input: String,
    pub(crate) list_scroll: usize,
    pub(crate) tree_scroll: usize,
    pub(crate) preview_scroll: u16,
    pub(crate) preview: Option<Preview>,
    pub(crate) preview_path: Option<PathBuf>,
    pub(crate) code_text: Option<ratatui::text::Text<'static>>,
    pub(crate) peek_open: bool,
    pub(crate) help_open: bool,
    pub(crate) should_quit: bool,
    pub(crate) page: usize,
    pub(crate) theme: Theme,
    pub(crate) toasts: Vec<(Toast<'static>, Instant)>,
    pub(crate) panes: PaneRects,
    pub(crate) view: View,
    pub(crate) git: GitUseCase<GitAdapter>,
    pub(crate) git_report: Option<GitReport>,
    pub(crate) git_dir: PathBuf,
    pub(crate) git_sel: usize,
    pub(crate) git_scroll: usize,
    pub(crate) git_tab: GitTab,
    pub(crate) git_branches: Vec<(String, bool)>,
    pub(crate) git_branch_sel: usize,
    pub(crate) git_branch_new: bool,
    /// Tag name input mode (`t` in branch tab).
    pub(crate) git_tag_new: bool,
    /// `git tag -l` output.
    pub(crate) git_tags: Vec<String>,
    pub(crate) git_log: Vec<String>,
    pub(crate) git_log_sel: usize,
    pub(crate) git_diff: String,
    pub(crate) git_diff_all: bool,
    /// Diff tab follows the Files-panel selection (`f` re-engages).
    pub(crate) git_diff_follow: bool,
    pub(crate) git_stash: Vec<String>,
    pub(crate) git_stash_sel: usize,
    pub(crate) git_stash_new: bool,
    pub(crate) lsp: LspManager,
    pub(crate) tree_pinned: bool,
    pub(crate) file_git: std::collections::HashMap<PathBuf, crate::domain::git::GitFileStatus>,
    /// Current git branch (from last status refresh).
    pub(crate) git_branch: String,
    /// Changed-file count (from last status refresh).
    pub(crate) git_changes: usize,
    pub(crate) agents: crate::adapters::agent::AgentManager,
    pub(crate) tasks: crate::adapters::tasks::TaskBoard,
    pub(crate) gh: crate::application::github::GithubUseCase<crate::adapters::github::Gh>,
    pub(crate) gh_probed: bool,
    pub(crate) gh_tab: crate::presentation::tui::github::GhTab,
    pub(crate) gh_rows: Vec<crate::presentation::tui::github::GhRow>,
    pub(crate) gh_sel: usize,
    pub(crate) notes: crate::application::notes::NotesUseCase<crate::adapters::notes::NoteStore>,
    pub(crate) note_sel: usize,
    pub(crate) tools: crate::application::tools::ToolsUseCase<crate::adapters::tools::ToolList>,
    pub(crate) tool_sel: usize,
    pub(crate) palette_sel: usize,
    /// Active palette tab index (0 = all).
    pub(crate) palette_tab: usize,
    /// Content-search hits + selection (`Mode::ContentSearch`).
    pub(crate) content_hits: Vec<crate::domain::models::SearchHit>,
    pub(crate) content_sel: usize,
    /// Whether the current query was already executed.
    pub(crate) content_done: bool,
    pub(crate) file_git_detail: Option<(Vec<String>, String, Vec<String>)>,
    pub(crate) file_blame: Vec<String>,
    pub(crate) preview_diff: bool,
    /// Hex-dump preview mode (`H`).
    pub(crate) preview_hex: bool,
    pub(crate) preview_diff_text: Option<String>,
    pub(crate) agent_suggest: Vec<String>,
    pub(crate) settings:
        crate::application::settings::SettingsUseCase<crate::adapters::settings::Settings>,
    pub(crate) setting_sel: usize,
    pub(crate) setting_cat: usize,
    /// Settings `/` search active + match cursor.
    pub(crate) setting_search: bool,
    pub(crate) setting_search_sel: usize,
    /// Bulk-select marks (absolute paths) + pending batch delete.
    pub(crate) marked: std::collections::HashSet<std::path::PathBuf>,
    pub(crate) batch_delete: Vec<std::path::PathBuf>,
    pub(crate) pending_digit: Option<(u8, std::time::Instant)>,
    pub(crate) tool_status: String,
    pub(crate) tools_rx: Option<std::sync::mpsc::Receiver<crate::adapters::tools::ToolList>>,
    pub(crate) tools_usage: bool,
    pub(crate) gh_rx: Option<std::sync::mpsc::Receiver<GhRxMsg>>,
    pub(crate) notes_cache: Vec<(String, std::path::PathBuf, u64)>,
    pub(crate) ask_input: String,
    pub(crate) ask_mode: usize,
    pub(crate) ask_busy: bool,
    pub(crate) ask_rx: Option<std::sync::mpsc::Receiver<String>>,
    /// Pending git background job (push/fetch/pull) result channel.
    pub(crate) git_job_rx:
        Option<std::sync::mpsc::Receiver<(String, std::result::Result<(), String>)>>,
    /// Async agent reply channel (deltas + final done).
    pub(crate) agent_rx: Option<std::sync::mpsc::Receiver<crate::adapters::agent_run::AgentEvent>>,
    /// Shared ZeroClaw ACP client (lazily spawned on first send).
    pub(crate) acp: Option<std::sync::Arc<std::sync::Mutex<crate::adapters::agent_run::AcpPool>>>,
    /// Set when ACP spawn/connect fails — fall back to one-shot cmd.
    pub(crate) acp_dead: bool,
    /// Pending agent permission prompts (FIFO).
    pub(crate) agent_approvals: Vec<crate::adapters::acp::ApprovalPrompt>,
    /// Chat history recall index (`↑`/`↓` in AgentChat mode).
    pub(crate) agent_hist_sel: Option<usize>,
    pub(crate) accordion: bool,
    pub(crate) pin_mode: usize,
    pub(crate) insp_tab: usize,
    pub(crate) note_filter: String,
    /// Tree pane tab: 0=tree 1=pin 2=recent.
    pub(crate) tree_tab: usize,
    /// Pinned dirs (session).
    pub(crate) pinned_dirs: Vec<std::path::PathBuf>,
    /// Recently visited dirs, newest first (session).
    pub(crate) recent_dirs: Vec<std::path::PathBuf>,
    pub(crate) preview_edit: bool,
    pub(crate) edit_buf: String,
    pub(crate) edit_cur: usize,
    pub(crate) completion: super::completion::CompletionState,
    pub(crate) help_cache: std::collections::HashMap<String, String>,
    pub(crate) help_rx: Option<std::sync::mpsc::Receiver<(String, String)>>,
    pub(crate) deps_cache: std::cell::RefCell<DepsCache>,
    pub(crate) cmd_sel: usize,
    pub(crate) watcher: Option<crate::adapters::watcher::Watcher>,
    pub(crate) watch_root: std::path::PathBuf,
    pub(crate) debug_sel: usize,
    pub(crate) setting_focus: usize,
    /// Agents left sidebar tab: 0 = files, 1 = sessions.
    pub(crate) agent_left: usize,
    /// Agents right sidebar tab: 0 = info, 1 = tasks.
    pub(crate) agent_right: usize,
    /// Agents panel focus: 0 = left sidebar, 1 = chat, 2 = right sidebar.
    pub(crate) agent_focus: usize,
    /// FilePick filtered-list cursor.
    pub(crate) pick_sel: usize,
    /// TaskPick cursor.
    pub(crate) taskpick_sel: usize,
    /// Last single-Enter timestamp (double-Enter opens with OS).
    pub(crate) last_enter: Option<std::time::Instant>,
    /// Last git status error (shown in the Git tab).
    pub(crate) git_error: String,
    /// Ctrl held — chord hint overlay visible.
    pub(crate) ctrl_held: bool,
    /// When the chord hint was last shown (auto-hide).
    pub(crate) ctrl_held_at: Option<std::time::Instant>,
    /// Mouse hit zones registered during the last render.
    pub(crate) mouse_zones: Vec<super::state::MouseZone>,
    /// Usage modal scroll + selected section.
    pub(crate) usage_scroll: u16,
    pub(crate) usage_sel: usize,
    /// Tasks panel focus: 0 = projects, 1 = board.
    pub(crate) task_focus: usize,
    /// Notes panel focus: 0 = list, 1 = content.
    pub(crate) note_focus: usize,
    /// Notes content scroll offset.
    pub(crate) note_scroll: u16,
    /// Tools panel focus: 0 = pm sidebar, 1 = list, 2 = detail.
    pub(crate) tool_focus: usize,
    /// Git panel focus: 0 = tabs, 1 = content, 2 = info.
    pub(crate) git_focus: usize,
    /// GitHub panel focus: 0 = sub-tabs, 1 = list.
    pub(crate) gh_focus: usize,
}

impl FilesTuiApp {
    /// Push a toast that expires after `secs` seconds.
    pub(crate) fn toast(&mut self, message: impl Into<String>, level: ToastLevel) {
        let msg = message.into();
        self.toasts
            .push((Toast::new(msg, level, &self.theme), Instant::now()));
        if self.toasts.len() > 5 {
            self.toasts.remove(0);
        }
    }

    /// Drop expired toasts and refresh the tree expansion for cwd.
    pub(crate) fn tick(&mut self) {
        self.flush_pending_digit();
        self.tick_completion();
        self.drain_channels();
        let cwd = self.uc.cwd().to_path_buf();
        if cwd != self.watch_root {
            self.watch_root = cwd.clone();
            self.watcher = crate::adapters::watcher::Watcher::watch(cwd);
        }
        if self
            .watcher
            .as_ref()
            .map(|w| w.take_dirty())
            .unwrap_or(false)
        {
            self.reload();
        }
        let now = Instant::now();
        self.toasts
            .retain(|(_, at)| now.duration_since(*at) < Duration::from_secs(4));
    }

    /// After any cwd change: expand ancestors so cwd is visible in the tree.
    pub(crate) fn sync_tree(&mut self) {
        self.tree.expand_ancestors(self.uc.cwd());
    }

    /// Active toast manager for rendering.
    pub(crate) fn toast_manager(&self) -> ToastManager<'static> {
        let active: Vec<Toast<'static>> = self.toasts.iter().map(|(t, _)| t.clone()).collect();
        ToastManager::new(&self.theme).toasts(active)
    }
}
