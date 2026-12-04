//! FilesTuiApp constructor — kept separate to respect the 250-line rule.

use std::path::PathBuf;

use crate::adapters::filesystem::FsAdapter;
use crate::adapters::git::GitAdapter;
use crate::adapters::lsp::LspManager;
use crate::adapters::preview::PreviewAdapter;
use crate::adapters::system::SystemAdapter;
use crate::application::git::GitUseCase;
use crate::application::tree::{fs_root, DirTree};
use crate::shared::kernel::Result;

use super::app::{Focus, GitTab, Mode, PaneRects, UseCase, View};
use super::theme::github_dark_dimmed;

use super::app::FilesTuiApp;

impl FilesTuiApp {
    pub fn new(start: Option<PathBuf>) -> Result<Self> {
        let cwd =
            start.unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
        let settings_dir = cwd.clone();
        let fs = FsAdapter::new();
        let uc = UseCase::new(&cwd, fs, PreviewAdapter::new(), SystemAdapter::new())?;
        let tree = DirTree::new(FsAdapter::new());
        let root = fs_root(uc.cwd());
        let lsp = LspManager::load(&cwd);
        let agents = crate::adapters::agent::AgentManager::load(&cwd);
        let tasks = crate::adapters::tasks::TaskBoard::load(&cwd);
        let gh =
            crate::application::github::GithubUseCase::new(crate::adapters::github::Gh::default());
        let notes = crate::application::notes::NotesUseCase::new(
            crate::adapters::notes::NoteStore::load(&settings_dir),
        );
        let tools = crate::application::tools::ToolsUseCase::new(
            crate::adapters::tools::ToolList::load(&settings_dir),
        );
        let mut app = Self {
            uc,
            tree,
            tree_root: root,
            tree_rows: vec![],
            tree_sel: 0,
            focus: Focus::List,
            mode: Mode::Normal,
            input: String::new(),
            list_scroll: 0,
            tree_scroll: 0,
            preview_scroll: 0,
            preview: None,
            preview_path: None,
            code_text: None,
            peek_open: false,
            help_open: false,
            should_quit: false,
            page: 15,
            theme: github_dark_dimmed(),
            toasts: vec![],
            panes: PaneRects::default(),
            // Files is home again — Tasks/Files also live inside the
            // Agents sidebars, so both places stay in sync.
            view: View::Files,
            git: GitUseCase::new(GitAdapter::new()),
            git_report: None,
            git_dir: cwd,
            git_sel: 0,
            git_scroll: 0,
            git_tab: GitTab::Status,
            git_branches: vec![],
            git_branch_sel: 0,
            git_branch_new: false,
            git_tag_new: false,
            git_tags: Vec::new(),
            git_log: vec![],
            git_log_sel: 0,
            git_diff: String::new(),
            git_diff_all: false,
            git_diff_follow: true,
            git_stash: vec![],
            git_stash_sel: 0,
            git_stash_new: false,
            lsp,
            tree_pinned: true,
            file_git: std::collections::HashMap::new(),
            git_branch: String::new(),
            git_changes: 0,
            agents,
            tasks,
            gh,
            gh_probed: false,
            gh_tab: crate::presentation::tui::github::GhTab::Prs,
            gh_rows: vec![],
            gh_sel: 0,
            notes,
            note_sel: 0,
            tools,
            tool_sel: 0,
            palette_sel: 0,
            palette_tab: 0,
            content_hits: Vec::new(),
            content_sel: 0,
            content_done: false,
            file_git_detail: None,
            file_blame: Vec::new(),
            preview_diff: false,
            preview_hex: false,
            preview_diff_text: None,
            agent_suggest: vec![],
            settings: crate::application::settings::SettingsUseCase::new(
                crate::adapters::settings::Settings::load(&settings_dir),
            ),
            setting_sel: 0,
            setting_cat: 0,
            setting_search: false,
            setting_search_sel: 0,
            marked: std::collections::HashSet::new(),
            batch_delete: Vec::new(),
            pending_digit: None,
            tool_status: String::new(),
            tools_rx: None,
            tools_usage: false,
            gh_rx: None,
            notes_cache: Vec::new(),
            ask_input: String::new(),
            ask_mode: 0,
            ask_busy: false,
            ask_rx: None,
            git_job_rx: None,
            agent_rx: None,
            acp: None,
            acp_dead: false,
            agent_approvals: Vec::new(),
            agent_hist_sel: None,
            accordion: false,
            pin_mode: 0,
            insp_tab: 0,
            note_filter: String::new(),
            tree_tab: 0,
            pinned_dirs: Vec::new(),
            recent_dirs: Vec::new(),
            preview_edit: false,
            edit_buf: String::new(),
            edit_cur: 0,
            completion: super::completion::CompletionState::default(),
            help_cache: std::collections::HashMap::new(),
            help_rx: None,
            deps_cache: std::cell::RefCell::new(None),
            cmd_sel: 0,
            watcher: None,
            watch_root: PathBuf::new(),
            debug_sel: 0,
            setting_focus: 0,
            agent_left: 1,
            agent_right: 0,
            agent_focus: 0,
            pick_sel: 0,
            taskpick_sel: 0,
            last_enter: None,
            git_error: String::new(),
            ctrl_held: false,
            ctrl_held_at: None,
            mouse_zones: Vec::new(),
            usage_scroll: 0,
            usage_sel: 0,
            task_focus: 1,
            note_focus: 0,
            note_scroll: 0,
            tool_focus: 1,
            git_focus: 1,
            gh_focus: 1,
        };
        app.refresh_file_git();
        // restore Places lists from settings
        let dec = |key: &str| -> Vec<std::path::PathBuf> {
            serde_json::from_str::<Vec<String>>(&app.settings.get(key, "[]"))
                .unwrap_or_default()
                .into_iter()
                .map(std::path::PathBuf::from)
                .collect()
        };
        app.pinned_dirs = dec("places.pinned");
        app.recent_dirs = dec("places.recent");
        app.apply_settings();
        // agents.autostart — seed a default session on first run
        if app.settings.get("agents.autostart", "off") == "on" && app.agents.sessions().is_empty() {
            app.agents.create("main", app.uc.cwd());
        }
        app.refresh_notes_cache();
        app.watch_root = app.uc.cwd().to_path_buf();
        app.watcher = crate::adapters::watcher::Watcher::watch(app.watch_root.clone());
        Ok(app)
    }
}
