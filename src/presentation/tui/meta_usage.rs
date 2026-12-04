//! Full usage screen data — `(section, [(keys, action)])` for `Mode::Usage`.
//! Split from `meta.rs`.

/// Full usage screen — `(section, [(keys, action)])` for `Mode::Usage`.
#[must_use]
pub fn usage_sections() -> Vec<(&'static str, Vec<(&'static str, &'static str)>)> {
    vec![
        (
            "Tabs & Global",
            vec![
                ("1-8 / Ctrl+1-8", "switch top-level tab"),
                (
                    "Ctrl+e g a t h n o s",
                    "tab chords: files git agents tasks github notes tools settings",
                ),
                ("Ctrl+I", "agents › info tab"),
                (": / Ctrl+K / Ctrl+P", "command palette (tabs ← →)"),
                ("?", "quick help overlay"),
                ("help", "this usage screen (palette → Help)"),
                ("q / Ctrl+C", "quit"),
                ("Esc", "close modal / cancel"),
                ("mouse", "click tab/panels/items · wheel scroll"),
            ],
        ),
        (
            "Files",
            vec![
                ("j k ↑ ↓", "move selection"),
                ("h l ← →", "parent dir / enter dir"),
                ("Enter", "preview — press again to open with OS"),
                ("a", "send file to AI (task + agent)"),
                ("/", "fuzzy filter"),
                ("\\", "search file contents (rg)"),
                (
                    "r o O d y x p c",
                    "rename · new file/dir · trash · yank/cut/paste · copy path",
                ),
                ("v V", "mark / clear marks"),
                ("R", "reload (or batch rename when marked)"),
                (". s S", "hidden · sort cycle · flip sort"),
                ("e", "accordion tree mode"),
                ("m", "pin dir · P pin mode"),
                ("~", "home dir"),
                ("space", "peek popup"),
                ("Tab", "cycle list/tree/preview focus"),
            ],
        ),
        (
            "Preview & Inspector",
            vec![
                ("j k PgUp PgDn", "scroll preview"),
                ("d", "toggle git diff"),
                ("H", "hex dump"),
                ("e", "edit file (Ctrl+S save)"),
                ("F", "format file"),
                ("[ ]", "inspector tab: info/deps/git"),
            ],
        ),
        (
            "Agents",
            vec![
                (", / .", "left sidebar: files | sessions"),
                ("- / =", "right sidebar: info | tasks"),
                ("Tab / ← →", "cycle panel focus"),
                ("j k ↑ ↓", "navigate focused panel"),
                ("Enter (files)", "insert @path into chat"),
                ("a (files)", "send file to AI + create task"),
                ("i", "chat input — @ mention · # task browser"),
                ("Ctrl+P", "fuzzy file picker for @-mentions"),
                ("n d e E r", "session new/del/export/export-all/rename"),
                ("x", "cancel running agent"),
                ("/help /clear /new /model /tpl", "chat slash commands"),
                ("t (tasks tab)", "new task · space cycle status"),
            ],
        ),
        (
            "Tasks",
            vec![
                ("j k ↑ ↓", "move in board"),
                ("h l ← →", "switch project / panel"),
                ("n", "new task"),
                ("x space", "cycle status todo→doing→done"),
                ("p", "cycle priority"),
                ("u o e", "due date · notes · rename"),
                ("[ ]", "move kanban column"),
                ("v", "list ↔ kanban"),
                ("d", "delete task"),
            ],
        ),
        (
            "Git",
            vec![
                ("Tab / ← →", "cycle sub-tab / panel focus"),
                ("j k ↑ ↓", "move in list"),
                ("space", "stage / unstage"),
                ("c", "commit (type message, Enter)"),
                ("P F f", "push · pull · fetch"),
                ("R", "refresh status"),
                ("r", "restore file"),
                ("d", "diff tab · delete branch (branch tab)"),
                ("n t", "new branch · new tag"),
                ("← →", "changes ↔ content ↔ info panels"),
            ],
        ),
        (
            "GitHub",
            vec![
                ("Tab / ← →", "cycle sub-tab"),
                (
                    "1-7 p i n a r c v",
                    "prs issues notifs actions releases commits repo",
                ),
                ("j k ↑ ↓", "move"),
                ("Enter", "open in browser"),
                ("R", "refresh"),
            ],
        ),
        (
            "Notes",
            vec![
                ("j k ↑ ↓", "move in note list"),
                ("← →", "sidebar ↔ content focus"),
                ("n", "new note"),
                ("e", "edit in OS editor"),
                ("d", "delete"),
                ("/", "filter notes"),
                ("c O E", "copy path · reveal · export all"),
            ],
        ),
        (
            "Tools",
            vec![
                ("j k ↑ ↓", "move in tool list"),
                ("← →", "pm ↔ list ↔ detail focus"),
                ("Enter", "detail modal"),
                ("U", "usage mode (tools/commands/markdown)"),
                ("v u x h", "version · update · run · --help"),
                ("p", "pin/unpin tool"),
                ("R", "rescan"),
            ],
        ),
        (
            "Settings",
            vec![
                ("Tab / ← →", "switch sidebar ↔ options panel"),
                ("j k ↑ ↓", "move selection"),
                ("h l space Enter", "change value"),
                ("/", "search settings"),
                ("r", "reset option"),
            ],
        ),
        (
            "Mouse",
            vec![
                ("click tab", "switch top-level tab"),
                ("click panel", "focus that panel"),
                ("click row", "select item"),
                ("wheel", "scroll hovered panel"),
            ],
        ),
    ]
}
