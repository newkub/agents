//! Non-interactive subcommands + headless prompt for `cli-agents`.
//!
//! All commands go through the `AgentOps` port (`AgentsUseCase`) so
//! the CLI and the TUI share the same session store and runner.
//! Session-management logic (find/create/rename/delete/export/
//! import/stats) lives in `application::agents` — this file only
//! parses args and formats output.

use std::path::{Path, PathBuf};

use cli_agents::adapters::agent::AgentManager;
use cli_agents::adapters::agent_cmd;
use cli_agents::adapters::settings::Settings;
use cli_agents::adapters::sqlite::SqliteDb;
use cli_agents::application::agents::AgentsUseCase;
use cli_agents::application::paths;
use cli_agents::application::ports::{AgentEvent, ApprovalPrompt};
use cli_agents::application::settings::SettingsUseCase;
use cli_agents::domain::agents::AgentSession;
use serde_json::{json, Value};

/// Result of dispatching CLI args.
pub enum Outcome {
    /// Launch the interactive TUI with this data dir; `select_last`
    /// resumes the most recently active session (`--continue`).
    Interactive { data_dir: PathBuf, select_last: bool },
    /// Command finished; exit 0.
    Done,
}

/// Parsed global flags + positional args.
struct Args {
    data_dir: Option<PathBuf>,
    json: bool,
    cont: bool,
    session: Option<String>,
    /// `--cwd` — working-dir override for the run (`work_dir` field).
    cwd: Option<PathBuf>,
    /// `--model` — per-invocation model override.
    model: Option<String>,
    /// `--no-acp` — disable the ACP protocol path for this run.
    no_acp: bool,
    /// `--tpl` — `[agents.templates]` name applied to the prompt.
    tpl: Option<String>,
    /// `--out` — output file for `session export`.
    out: Option<PathBuf>,
    /// `--follow` — `attach` keeps tailing for new messages.
    follow: bool,
    positional: Vec<String>,
}

/// Parse argv (after the binary name). `--data-dir`/`--session`/
/// `--cwd`/`--model`/`--tpl`/`--out` accept `=v` or a following value;
/// `-c`/`--continue`, `--json`, `--no-acp`, `--follow` are flags;
/// `--` forces the rest to be a headless prompt.
fn parse(args: &[String]) -> Result<Args, String> {
    let mut a = Args {
        data_dir: None,
        json: false,
        cont: false,
        session: None,
        cwd: None,
        model: None,
        no_acp: false,
        tpl: None,
        out: None,
        follow: false,
        positional: vec![],
    };
    let mut i = 0;
    let mut prompt_mode = false;
    while i < args.len() {
        let s = &args[i];
        if prompt_mode {
            a.positional.push(s.clone());
        } else if let Some(v) = s.strip_prefix("--data-dir=") {
            a.data_dir = Some(PathBuf::from(v));
        } else if s == "--data-dir" {
            i += 1;
            a.data_dir = args.get(i).map(PathBuf::from);
            if a.data_dir.is_none() {
                return Err("--data-dir needs a value".into());
            }
        } else if let Some(v) = s.strip_prefix("--session=") {
            a.session = Some(v.to_string());
        } else if s == "--session" || s == "-s" {
            i += 1;
            a.session = args.get(i).cloned();
            if a.session.is_none() {
                return Err("--session needs a value".into());
            }
        } else if let Some(v) = s.strip_prefix("--cwd=") {
            a.cwd = Some(PathBuf::from(v));
        } else if s == "--cwd" {
            i += 1;
            a.cwd = args.get(i).map(PathBuf::from);
            if a.cwd.is_none() {
                return Err("--cwd needs a value".into());
            }
        } else if let Some(v) = s.strip_prefix("--model=") {
            a.model = Some(v.to_string());
        } else if s == "--model" {
            i += 1;
            a.model = args.get(i).cloned();
            if a.model.is_none() {
                return Err("--model needs a value".into());
            }
        } else if let Some(v) = s.strip_prefix("--tpl=") {
            a.tpl = Some(v.to_string());
        } else if s == "--tpl" {
            i += 1;
            a.tpl = args.get(i).cloned();
            if a.tpl.is_none() {
                return Err("--tpl needs a value".into());
            }
        } else if let Some(v) = s.strip_prefix("--out=") {
            a.out = Some(PathBuf::from(v));
        } else if s == "--out" {
            i += 1;
            a.out = args.get(i).map(PathBuf::from);
            if a.out.is_none() {
                return Err("--out needs a value".into());
            }
        } else if s == "--json" {
            a.json = true;
        } else if s == "-c" || s == "--continue" {
            a.cont = true;
        } else if s == "--no-acp" {
            a.no_acp = true;
        } else if s == "--follow" || s == "-f" {
            a.follow = true;
        } else if s == "--" {
            prompt_mode = true;
        } else if s == "--help" || s == "-h" {
            a.positional.push(s.clone());
        } else if let Some(v) = s.strip_prefix("--") {
            return Err(format!("unknown flag --{v}"));
        } else {
            a.positional.push(s.clone());
        }
        i += 1;
    }
    Ok(a)
}

/// Working dir for sessions/prompts — the process cwd.
fn work_dir() -> PathBuf {
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

/// Resolve a `--cwd` value to an absolute path (canonicalized when
/// possible, else joined to the process cwd).
fn resolve_dir(p: &Path) -> PathBuf {
    let abs = if p.is_absolute() {
        p.to_path_buf()
    } else {
        work_dir().join(p)
    };
    let canon = std::fs::canonicalize(&abs).unwrap_or(abs);
    // Strip the Windows `\\?\` verbatim prefix canonicalize adds.
    let s = canon.to_string_lossy();
    if let Some(stripped) = s.strip_prefix("\\\\?\\") {
        PathBuf::from(stripped)
    } else {
        canon
    }
}

/// Build the use case for `data_dir` + cwd, applying settings and
/// per-invocation flag overrides (`--model`, `--no-acp`).
fn build_uc(data_dir: &Path, a: &Args) -> Result<AgentsUseCase<AgentManager>, String> {
    let work = work_dir();
    let manager = AgentManager::load(data_dir, &work);
    let settings = SettingsUseCase::new(Settings::load(data_dir));
    let mut uc = AgentsUseCase::new(manager);
    uc.set_acp(settings.get("agents.acp", "on") == "on" && !a.no_acp);
    match &a.model {
        // `--model` overrides `agents.model`; empty string clears.
        Some(m) => uc.set_model(m),
        None => {
            let model = settings.get("agents.model", "");
            if !model.is_empty() {
                uc.set_model(&model);
            }
        }
    }
    if let Some(name) = &a.session {
        let idx = uc
            .find(name)
            .ok_or_else(|| format!("session not found: {name}"))?;
        uc.select(idx);
    } else {
        uc.select_last();
    }
    Ok(uc)
}

/// Apply `--tpl <name>`: expand the `[agents.templates]` prompt with
/// `{input}` = the user's prompt, `{cwd}` = effective work dir,
/// `{alias}` = session name. Resolved against the session work dir.
fn apply_tpl(
    uc: &AgentsUseCase<AgentManager>,
    a: &Args,
    prompt: &str,
) -> Result<String, String> {
    let Some(tpl_name) = &a.tpl else {
        return Ok(prompt.to_string());
    };
    let work = uc
        .active()
        .map(|s| s.work_dir().to_path_buf())
        .unwrap_or_else(work_dir);
    let tpls = uc.templates(&work);
    let want = tpl_name.trim();
    let found = tpls
        .iter()
        .find(|(n, _)| n == want)
        .or_else(|| {
            let w = want.to_lowercase();
            tpls.iter().find(|(n, _)| n.to_lowercase() == w)
        })
        .map(|(_, t)| t.clone());
    let Some(tpl) = found else {
        return Err(format!("template not found: {tpl_name}"));
    };
    let alias = uc
        .active()
        .map(|s| s.name.clone())
        .unwrap_or_default();
    Ok(agent_cmd::expand_template(&tpl, prompt, &work, &alias))
}

/// Dispatch argv → TUI launch, a subcommand, or a headless prompt.
pub fn dispatch(args: Vec<String>) -> Result<Outcome, String> {
    let a = parse(&args)?;
    let dir = paths::data_dir(a.data_dir.as_deref());

    // Headless prompt: `--` seen, or first positional isn't a command.
    let is_cmd = matches!(
        a.positional.first().map(String::as_str),
        Some(
            "tui" | "help"
                | "--help"
                | "-h"
                | "sessions"
                | "session"
                | "new"
                | "delete"
                | "export"
                | "attach"
                | "stats"
        )
    );
    if !a.positional.is_empty() && !is_cmd {
        let prompt = a.positional.join(" ");
        let mut uc = build_uc(&dir, &a)?;
        if let Some(cwd) = &a.cwd {
            uc.set_work_dir(&resolve_dir(cwd));
        }
        let prompt = apply_tpl(&uc, &a, &prompt)?;
        return cmd_prompt(uc, &prompt).map(|_| Outcome::Done);
    }

    let Some(cmd) = a.positional.first().map(String::as_str) else {
        return Ok(Outcome::Interactive {
            data_dir: dir,
            select_last: a.cont,
        });
    };
    let rest = &a.positional[1..];

    match cmd {
        "tui" => Ok(Outcome::Interactive {
            data_dir: dir,
            select_last: a.cont,
        }),
        "help" | "--help" | "-h" => {
            print_usage();
            Ok(Outcome::Done)
        }
        "sessions" => {
            no_args(rest)?;
            let uc = build_uc(&dir, &a)?;
            cmd_sessions(&uc, a.json);
            Ok(Outcome::Done)
        }
        "session" => match rest.first().map(String::as_str) {
            Some("list") => {
                no_args(&rest[1..])?;
                let uc = build_uc(&dir, &a)?;
                cmd_sessions(&uc, a.json);
                Ok(Outcome::Done)
            }
            Some("export") => {
                let name = one_arg(&rest[1..], "session export <name>")?;
                cmd_session_export(&dir, &a, name)?;
                Ok(Outcome::Done)
            }
            Some("import") => {
                let file = one_arg(&rest[1..], "session import <file>")?;
                cmd_session_import(&dir, &a, file)?;
                Ok(Outcome::Done)
            }
            _ => Err(
                "usage: cli-agents session list|export <name> [--out f]|import <file>"
                    .into(),
            ),
        },
        "new" => {
            let name = one_arg(rest, "new <name>")?;
            cmd_new(&dir, &a, name)?;
            Ok(Outcome::Done)
        }
        "delete" => {
            let name = one_arg(rest, "delete <name>")?;
            cmd_delete(&dir, &a, name)?;
            Ok(Outcome::Done)
        }
        "export" => {
            let name = one_arg(rest, "export <name>")?;
            cmd_export(&dir, &a, name)?;
            Ok(Outcome::Done)
        }
        "attach" => {
            let name = one_arg(rest, "attach <name> [--follow]")?;
            cmd_attach(&dir, &a, name)?;
            Ok(Outcome::Done)
        }
        "stats" => {
            no_args(rest)?;
            let uc = build_uc(&dir, &a)?;
            cmd_stats(&uc, &a)?;
            Ok(Outcome::Done)
        }
        other => Err(format!(
            "unknown command '{other}' — try `cli-agents help`"
        )),
    }
}

fn print_usage() {
    println!(
        "cli-agents — headless-first coding-agent CLI + TUI\n\
         \n\
         USAGE:\n\
         \x20   cli-agents [tui] [--continue] [--data-dir <dir>]   interactive TUI (default)\n\
         \x20   cli-agents \"<prompt>\" [flags]                   run agent headless, stream reply\n\
         \x20   cli-agents <cmd> [args] [--json] [--data-dir <dir>]\n\
         \n\
         COMMANDS:\n\
         \x20   sessions | session list              list agent sessions\n\
         \x20   new <name>                           create a session\n\
         \x20   delete <name>                        delete a session\n\
         \x20   export <name>                        export session log to <data>/chats/ (markdown)\n\
         \x20   session export <name> [--out f]     export session as JSON\n\
         \x20   session import <file>                import session(s) from JSON\n\
         \x20   attach <name> [--follow] [-f]       tail session messages from agents.db\n\
         \x20   stats [--session <name>] [--json]   message/char counts per session\n\
         \n\
         FLAGS:\n\
         \x20   -c, --continue             resume most recent session (TUI + prompt)\n\
         \x20   --session <name>           use a named session\n\
         \x20   --cwd <dir>                run the agent in <dir> (session stays in data dir)\n\
         \x20   --model <name>             override agents.model for this run\n\
         \x20   --no-acp                   disable the ZeroClaw ACP path (one-shot runner)\n\
         \x20   --tpl <name>               apply a [agents.templates] prompt to the input\n\
         \x20   --out <file>               output file (session export)\n\
         \x20   --follow, -f               attach: keep tailing for new messages\n\
         \x20   --data-dir <dir>           data dir (env CLI_AGENTS_HOME, default ~/cli-agents)\n\
         \x20   --json                     machine-readable output (list commands)\n\
         \x20   --                         treat all following args as the prompt\n\
         \n\
         Headless approvals: permission prompts auto-deny unless the command\n\
         matches `[agents] allow` in cli-agents.toml — entries are exact\n\
         strings or prefix globs (`\"cargo *\"` allows any cargo command,\n\
         `\"*\"` allows everything). Matching checks the prompt title and\n\
         option labels.\n\
         \n\
         Backend: ZeroClaw ACP (`zeroclaw acp`) when available, else the\n\
         `cli-agents.toml` `[agents] cmd` template (default\n\
         `zeroclaw agent -a {{alias}} -m {{msg}}`)."
    );
}

fn no_args(args: &[String]) -> Result<(), String> {
    if args.is_empty() {
        Ok(())
    } else {
        Err(format!("unexpected argument '{}'", args[0]))
    }
}

fn one_arg<'a>(args: &'a [String], usage: &str) -> Result<&'a str, String> {
    match args {
        [name] => Ok(name.as_str()),
        [] => Err(format!("missing argument — usage: cli-agents {usage}")),
        _ => Err(format!("too many arguments — usage: cli-agents {usage}")),
    }
}

fn cmd_sessions(uc: &AgentsUseCase<AgentManager>, json: bool) {
    let sessions = uc.sessions();
    if json {
        let v: Vec<Value> = sessions
            .iter()
            .enumerate()
            .map(|(i, s)| {
                json!({
                    "name": s.name,
                    "dir": s.dir,
                    "work_dir": s.work_dir(),
                    "messages": s.log.len(),
                    "last_at": s.last_at(),
                    "active": i == uc.sel(),
                })
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
        return;
    }
    if sessions.is_empty() {
        println!("(no sessions)");
        return;
    }
    for (i, s) in sessions.iter().enumerate() {
        let mark = if i == uc.sel() { "*" } else { " " };
        println!(
            "{mark} {}\t{} msg(s)\t{}\t{}",
            s.name,
            s.log.len(),
            fmt_time(s.last_at()),
            s.work_dir().display()
        );
    }
}

fn fmt_time(at: u64) -> String {
    chrono::DateTime::from_timestamp(at as i64, 0)
        .map(|d| d.format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_else(|| "—".into())
}

fn cmd_new(dir: &Path, a: &Args, name: &str) -> Result<(), String> {
    let mut uc = build_uc(dir, a)?;
    let work = work_dir();
    uc.create_session(name, &work).map_err(|e| e.to_string())?;
    if let Some(cwd) = &a.cwd {
        uc.set_work_dir(&resolve_dir(cwd));
    }
    if a.json {
        println!(
            "{}",
            json!({"name": name, "dir": work, "work_dir": a.cwd}).to_string()
        );
    } else {
        println!("created session '{name}'");
    }
    Ok(())
}

fn cmd_delete(dir: &Path, a: &Args, name: &str) -> Result<(), String> {
    let mut uc = build_uc(dir, a)?;
    uc.delete_named(name).map_err(|e| e.to_string())?;
    if a.json {
        println!("{}", json!({"deleted": name}).to_string());
    } else {
        println!("deleted session '{name}'");
    }
    Ok(())
}

fn cmd_export(dir: &Path, a: &Args, name: &str) -> Result<(), String> {
    let mut uc = build_uc(dir, a)?;
    let idx = uc
        .find(name)
        .ok_or_else(|| format!("session not found: {name}"))?;
    uc.select(idx);
    let path = uc.export_active(dir).map_err(|e| e.to_string())?;
    if a.json {
        println!("{}", json!({"name": name, "out": path}).to_string());
    } else {
        println!("exported {name} → {}", path.display());
    }
    Ok(())
}

/// `session export <name> [--out f]` — JSON snapshot of the session.
fn cmd_session_export(dir: &Path, a: &Args, name: &str) -> Result<(), String> {
    let uc = build_uc(dir, a)?;
    let path = uc
        .export_named(name, dir, a.out.as_deref())
        .map_err(|e| e.to_string())?;
    if a.json {
        println!("{}", json!({"name": name, "out": path}).to_string());
    } else {
        println!("exported {name} → {}", path.display());
    }
    Ok(())
}

/// `session import <file>` — restore session(s) from JSON.
fn cmd_session_import(dir: &Path, a: &Args, file: &str) -> Result<(), String> {
    let mut uc = build_uc(dir, a)?;
    let names = uc
        .import_session(Path::new(file))
        .map_err(|e| e.to_string())?;
    if a.json {
        println!("{}", json!({"imported": names}).to_string());
    } else {
        println!("imported session(s): {}", names.join(", "));
    }
    Ok(())
}

/// `attach <name> [--follow]` — print session messages from the store,
/// optionally looping to tail new ones.
fn cmd_attach(dir: &Path, a: &Args, name: &str) -> Result<(), String> {
    let _ = build_uc(dir, a)?; // validates data dir is usable
    let sess = read_session(dir, name)?
        .ok_or_else(|| format!("session not found: {name}"))?;
    print_session_msgs(&sess, a.json, 0);
    if !a.follow {
        return Ok(());
    }
    eprintln!("… following '{name}' — Ctrl-C to stop");
    let mut seen = sess.log.len();
    loop {
        std::thread::sleep(std::time::Duration::from_millis(700));
        match read_session(dir, name)? {
            Some(s) => {
                if s.log.len() < seen {
                    // Log was cleared/replaced — restart the tail.
                    seen = 0;
                }
                if s.log.len() > seen {
                    print_session_msgs(&s, a.json, seen);
                    seen = s.log.len();
                }
            }
            None => {
                eprintln!("session '{name}' disappeared");
                return Ok(());
            }
        }
    }
}

/// Read one session from `<data>/agents.db` (JSON blob per row),
/// falling back to legacy `agents.json`. `None` when absent.
fn read_session(data: &Path, name: &str) -> Result<Option<AgentSession>, String> {
    let want = name.trim().to_lowercase();
    let mut found = None;
    let mut db_had_rows = false;
    if let Some(db) = SqliteDb::open(data) {
        if let Ok(rows) = db.agents_all() {
            db_had_rows = !rows.is_empty();
            for r in rows {
                if let Ok(s) = serde_json::from_str::<AgentSession>(&r.data) {
                    if s.name.trim().eq_ignore_ascii_case(&want) || s.name == name {
                        found = Some(s);
                        break;
                    }
                }
            }
        }
    }
    if found.is_none() && !db_had_rows {
        // Legacy JSON fallback (same rule as AgentManager::load).
        let p = data.join("agents.json");
        if let Ok(text) = std::fs::read_to_string(&p) {
            if let Ok(list) = serde_json::from_str::<Vec<AgentSession>>(&text) {
                found = list
                    .into_iter()
                    .find(|s| s.name.trim().eq_ignore_ascii_case(&want) || s.name == name);
            }
        }
    }
    Ok(found)
}

/// Print messages `log[from..]` — text or one-JSON-object-per-line.
fn print_session_msgs(sess: &AgentSession, json: bool, from: usize) {
    for m in sess.log.iter().skip(from) {
        if json {
            let v = json!({
                "session": sess.name,
                "role": m.role,
                "text": m.text,
                "at": m.at,
            });
            println!("{}", serde_json::to_string(&v).unwrap_or_default());
        } else {
            println!("[{}] {}", m.role, fmt_time(m.at));
            println!("{}", m.text);
            println!();
        }
    }
}

/// `stats [--session <name>] [--json]` — honest usage counts.
fn cmd_stats(uc: &AgentsUseCase<AgentManager>, a: &Args) -> Result<(), String> {
    if let Some(name) = &a.session {
        if uc.find(name).is_none() {
            return Err(format!("session not found: {name}"));
        }
    }
    let rows = uc.stats(a.session.as_deref());
    if a.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&rows).unwrap_or_default()
        );
        return Ok(());
    }
    for s in &rows {
        println!(
            "{}: {} msg(s) — user {} · agent {} · tool {} · {} chars · \
             tokens: n/a (backend does not report usage) · last {}",
            s.name,
            s.messages,
            s.user,
            s.agent,
            s.tool,
            s.chars,
            fmt_time(s.last_at),
        );
    }
    Ok(())
}

/// Headless prompt — stream agent output to stdout, exit.
/// ACP deltas print as they arrive; permission prompts auto-deny
/// unless they match the `[agents] allow` allowlist; the one-shot
/// fallback prints its reply.
fn cmd_prompt(mut uc: AgentsUseCase<AgentManager>, prompt: &str) -> Result<(), String> {
    // Allowlist resolved from the session's effective work dir.
    let allow = uc
        .active()
        .map(|s| agent_cmd::agent_allow(s.work_dir()))
        .unwrap_or_default();
    let rx = uc.send(prompt).map_err(|e| e.to_string())?;
    use std::io::Write;
    let mut saw_delta = false;
    let mut final_text = String::new();
    loop {
        match rx.recv() {
            Ok(ev) => {
                match &ev {
                    AgentEvent::Delta(d) => {
                        print!("{d}");
                        let _ = std::io::stdout().flush();
                        saw_delta = true;
                    }
                    AgentEvent::Tool(t) => {
                        eprintln!("\x1b[2m⚙ {t}\x1b[0m");
                    }
                    AgentEvent::Done(t) => final_text = t.clone(),
                    AgentEvent::Approval(_) => {}
                }
                let done = matches!(ev, AgentEvent::Done(_));
                if let Some(ap) = uc.apply_event(ev) {
                    if approval_allowed(&allow, &ap) {
                        let _ = ap.respond.send(allow_choice(&ap));
                        eprintln!(
                            "\x1b[32mapproval granted by [agents] allow: {}\x1b[0m",
                            ap.title
                        );
                    } else {
                        // Headless default: auto-deny permission prompts.
                        eprintln!(
                            "\x1b[33mapproval requested: {} — auto-denied (headless)\x1b[0m",
                            ap.title
                        );
                        let _ = ap.respond.send(None);
                    }
                }
                if done {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    if !saw_delta && !final_text.is_empty() {
        println!("{final_text}");
    }
    if !final_text.is_empty() && !final_text.ends_with('\n') {
        println!();
    }
    Ok(())
}

/// Does the allowlist cover this prompt? Matches the title and each
/// option label (exact or trailing-`*` prefix glob).
fn approval_allowed(allow: &[String], ap: &ApprovalPrompt) -> bool {
    if allow.is_empty() {
        return false;
    }
    if agent_cmd::allow_match(allow, &ap.title) {
        return true;
    }
    ap.options
        .iter()
        .any(|(_, label)| agent_cmd::allow_match(allow, label))
}

/// Pick the "allow" option for an auto-approved prompt — prefers an
/// option whose id/label mentions allow, else the first option.
fn allow_choice(ap: &ApprovalPrompt) -> Option<String> {
    ap.options
        .iter()
        .find(|(id, label)| {
            format!("{id} {label}")
                .to_lowercase()
                .contains("allow")
        })
        .or_else(|| ap.options.first())
        .map(|(id, _)| id.clone())
}
