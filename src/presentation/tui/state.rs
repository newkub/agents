//! App state enums — focus/view/mode/pane rects (split from app.rs).

use ratatui::layout::Rect;

/// Which pane has keyboard focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    /// Main file list.
    List,
    /// Sidebar directory tree.
    Tree,
    /// Preview pane.
    Preview,
    /// Right inspector pane (info/deps/git/outline).
    Inspector,
}

/// Which top-level tab is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    /// File explorer (tree + list + preview).
    Files,
    /// Git status tab.
    Git,
    /// Agent sessions tab (ZeroClaw-backed).
    Agents,
    /// Task board tab (projects + list/kanban).
    Tasks,
    /// GitHub tab (gh CLI — PRs/issues/notifications).
    GitHub,
    /// Notes tab (sidebar + markdown).
    Notes,
    /// Dev tools tab (package-manager + custom tools).
    Tools,
    /// Settings tab (sidebar + option editor).
    Settings,
    /// Debug tab (visible when debug.enabled=on).
    Debug,
}

impl View {
    /// Index into [`super::meta::TABS`] — `None` for Debug (hidden tab).
    #[must_use]
    pub fn tab_index(self) -> Option<usize> {
        use View::*;
        Some(match self {
            Files => 0,
            Git => 1,
            Agents => 2,
            Tasks => 3,
            GitHub => 4,
            Notes => 5,
            Tools => 6,
            Settings => 7,
            Debug => return None,
        })
    }
}

/// Git tab sub-views (gitui-style).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitTab {
    /// Working-tree status + stage/commit/push.
    Status,
    /// Commit form (message + staged summary).
    Commit,
    /// Branch list — checkout / create.
    Branch,
    /// Recent commit log.
    Log,
    /// Diff view — selected file or all changes.
    Diff,
    /// Stash list — push/pop/drop.
    Stash,
}

impl GitTab {
    /// All sub-tabs in order.
    pub const ALL: [GitTab; 6] = [
        GitTab::Status,
        GitTab::Commit,
        GitTab::Branch,
        GitTab::Log,
        GitTab::Diff,
        GitTab::Stash,
    ];
}

/// Modal/input mode the app is in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode {
    /// Normal navigation.
    Normal,
    /// `/` incremental filter — `input` holds the query.
    Filter,
    /// `r` rename — `input` holds the new name.
    Rename,
    /// `R` with marks — `input` holds the rename pattern.
    BatchRename,
    /// `o`/`O` create — `input` holds the name; bool = is_dir.
    New(bool),
    /// `d` delete confirmation.
    ConfirmDelete,
    /// `c` in Git tab — `input` holds the commit message.
    GitCommit,
    /// `i` in Agents tab — `input` holds the chat message.
    AgentChat,
    /// `n` in Tasks tab — `input` holds the new task title.
    TaskNew,
    /// `n` in Notes tab — `input` holds the new note name.
    NoteNew,
    /// `:` command palette — `input` holds the query.
    Palette,
    /// `a` ask overlay — agent or google mode.
    Ask,
    /// Preview edit mode.
    PreviewEdit,
    /// Notes `/` filter input.
    NoteFilter,
    /// Agents `r` rename session.
    AgentRename,
    /// Tasks `e` rename title.
    TaskRename,
    /// Task notes edit input.
    TaskNote,
    /// Task due-date input.
    TaskDue,
    /// `\` content search — `input` holds the query; results in `content_hits`.
    ContentSearch,
    /// `Ctrl+P` in Agents — fuzzy file picker for `@`-mentions.
    FilePick,
    /// `#` in AgentChat — interactive task browser modal.
    TaskPick,
    /// `help` command — full interactive usage screen.
    Usage,
    /// `Enter` on a Tools row — detail modal for that tool.
    ToolPeek,
}

/// Last computed pane rectangles — used for mouse hit-testing.
#[derive(Debug, Default, Clone, Copy)]
pub struct PaneRects {
    /// Sidebar tree area.
    pub tree: Option<Rect>,
    /// Main list area.
    pub list: Option<Rect>,
    /// Preview area.
    pub preview: Option<Rect>,
}

/// A clickable/scrollable region registered during render.
#[derive(Debug, Clone)]
pub struct MouseZone {
    /// Screen rect that activates this zone.
    pub area: Rect,
    /// What the zone does.
    pub kind: ZoneKind,
}

/// Zone behaviour — view-local panel ids are interpreted per `View`.
#[derive(Debug, Clone, Copy)]
pub enum ZoneKind {
    /// Top tab bar — `usize` = index into `meta::TABS`.
    Tab(usize),
    /// Focus-only panel — click moves panel focus (view-local index).
    Panel(u8),
    /// Scrollable content — wheel scrolls this panel's offset.
    Scroll(u8),
    /// Selectable list — click picks the row under the cursor.
    /// `content` is the inner rect whose first row maps to index 0.
    Item { panel: u8, content: Rect },
}
