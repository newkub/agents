//! Palette command table + fuzzy filter (split from palette.rs).

use ratatui_ui::fuzzy_score;

use super::palette::PaletteAction;

fn commands() -> Vec<(&'static str, &'static str, PaletteAction, &'static str)> {
    vec![
        ("Go to Files", "1", PaletteAction::Tab(0), "navigate"),
        ("Go to Git", "2", PaletteAction::Tab(1), "navigate"),
        ("Go to Agents", "3", PaletteAction::Tab(2), "navigate"),
        ("Go to Tasks", "4", PaletteAction::Tab(3), "navigate"),
        ("Go to GitHub", "5", PaletteAction::Tab(4), "navigate"),
        ("Go to Tools", "6", PaletteAction::Tab(5), "navigate"),
        ("Go to Settings", "7", PaletteAction::Tab(6), "navigate"),
        ("Toggle files/git", "t", PaletteAction::ToggleGit, "files"),
        ("Yank file", "y", PaletteAction::Yank, "files"),
        ("Paste", "p", PaletteAction::Paste, "files"),
        ("Rename file", "r", PaletteAction::Rename, "files"),
        ("New file", "o", PaletteAction::NewFile, "files"),
        ("New directory", "O", PaletteAction::NewDir, "files"),
        ("Delete to trash", "d", PaletteAction::Delete, "files"),
        (
            "Open with default app",
            "Enter",
            PaletteAction::Open,
            "files",
        ),
        ("Copy path", "c", PaletteAction::CopyPath, "files"),
        ("Filter files", "/", PaletteAction::Filter, "files"),
        (
            "Search file contents",
            "\\",
            PaletteAction::ContentSearch,
            "files",
        ),
        (
            "Git: stage/unstage",
            "space",
            PaletteAction::GitStage,
            "git",
        ),
        ("Git: commit", "c", PaletteAction::GitCommit, "git"),
        ("Git: push", "P", PaletteAction::GitPush, "git"),
        ("Git: refresh", "R", PaletteAction::GitRefresh, "git"),
        ("Git: fetch", "f", PaletteAction::GitFetch, "git"),
        ("Git: pull", "F", PaletteAction::GitPull, "git"),
        (
            "Agents: new session",
            "n",
            PaletteAction::AgentNew,
            "agents",
        ),
        (
            "Agents: send message",
            "i",
            PaletteAction::AgentChat,
            "agents",
        ),
        ("Ask agent / Google", "a", PaletteAction::Ask, "agents"),
        ("Tasks: new task", "n", PaletteAction::TaskNew, "tasks"),
        (
            "Tasks: toggle kanban",
            "v",
            PaletteAction::TaskKanban,
            "tasks",
        ),
        ("Tools: rescan", "R", PaletteAction::ToolRescan, "tools"),
        (
            "Toggle accordion tree",
            "e",
            PaletteAction::Accordion,
            "files",
        ),
        (
            "Preview: edit mode",
            "e",
            PaletteAction::PreviewEdit,
            "files",
        ),
        (
            "Preview: diff mode",
            "d",
            PaletteAction::PreviewDiff,
            "files",
        ),
        ("Help", "help", PaletteAction::Help, "system"),
        ("Quit", "q", PaletteAction::Quit, "system"),
    ]
}

/// Palette tab categories, in display order.
pub(crate) const PALETTE_TABS: [&str; 8] = [
    "all", "navigate", "files", "git", "agents", "tasks", "tools", "system",
];

pub(crate) type Filtered = Vec<(&'static str, &'static str, PaletteAction, usize)>;

pub(crate) fn filter_commands(query: &str, tab: usize) -> Filtered {
    let cat = PALETTE_TABS.get(tab).copied().unwrap_or("all");
    let mut rows: Filtered = commands()
        .into_iter()
        .filter(|(_, _, _, c)| cat == "all" || *c == cat)
        .filter_map(|(label, hint, action, _)| {
            let score = if query.is_empty() {
                Some(0)
            } else {
                fuzzy_score(query, label).or_else(|| fuzzy_score(query, hint))
            }?;
            Some((label, hint, action, score))
        })
        .collect();
    rows.sort_by_key(|r| std::cmp::Reverse(r.3));
    rows
}
