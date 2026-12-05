//! Non-interactive subcommands + headless prompt for `cli-agents`.
//!
//! All commands go through the `AgentOps` port (`AgentsUseCase`) so
//! the CLI and the TUI share the same session store and runner.

use std::path::{Path, PathBuf};

use cli_agents::adapters::agent::AgentManager;
use cli_agents::adapters::settings::Settings;
use cli_agents::application::agents::AgentsUseCase;
use cli_agents::application::paths;
use cli_agents::application::ports::AgentEvent;
use cli_agents::application::settings::SettingsUseCase;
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
    positional: Vec<String>,
}

/// Parse argv (after the binary name). `--data-dir`/`--session`
/// accept `=v` or a following value; `-c`/`--continue`, `--json` are
/// flags; `--` forces the rest to be a headless prompt.
fn parse(args: &[String]) -> Result<Args, String> {
    let mut a = Args {
        data_dir: None,
        json: false,
        cont: false,
        session: None,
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
        } else if s == "--json" {
            a.json = true;
        } else if s == "-c" || s == "--continue" {
            a.cont = true;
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

/// Build the use case for `data_dir` + cwd, applying settings and
/// session selection flags.
fn build_uc(data_dir: &Path, a: &Args) -> Result<AgentsUseCase<AgentManager>, String> {
    let work = work_dir();
    let manager = AgentManager::load(data_dir, &work);
    let settings = SettingsUseCase::new(Settings::load(data_dir));
    let mut uc = AgentsUseCase::new(manager);
    uc.set_acp(settings.get("agents.acp", "on") == "on");
    let model = settings.get("agents.model", "");
    if !model.is_empty() {
        uc.set_model(&model);
    }
    if let Some(name) = &a.session {
        let idx = find_session(&uc, name)
            .ok_or_else(|| format!("session not found: {name}"))?;
        uc.select(idx);
    } else if a.cont {
        uc.select_last();
    } else {
        uc.select_last();
    }
    Ok(uc)
}

/// Find a session index by exact then case-insensitive name match.
fn find_session(uc: &AgentsUseCase<AgentManager>, name: &str) -> Option<usize> {
    let want = name.trim();
    uc.sessions()
        .iter()
        .position(|s| s.name == want)
        .or_else(|| {
            let w = want.to_lowercase();
            uc.sessions().iter().position(|s| s.name.to_lowercase() == w)
        })
}

/// Dispatch argv → TUI launch, a subcommand, or a headless prompt.
pub fn dispatch(args: Vec<String>) -> Result<Outcome, String> {
    let a = parse(&args)?;
    let dir = paths::data_dir(a.data_dir.as_deref());

    // Headless prompt: `--` seen, or first positional isn't a command.
    let is_cmd = matches!(
        a.positional.first().map(String::as_str),
        Some("tui" | "help" | "--help" | "-h" | "sessions" | "session" | "new" | "delete" | "export")
    );
    if !a.positional.is_empty() && !is_cmd {
        let prompt = a.positional.join(" ");
        let uc = build_uc(&dir, &a)?;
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
            _ => Err("usage: cli-agents session list".into()),
        },
        "new" => {
            let name = one_arg(rest, "new <name>")?;
            cmd_new(&dir, &a, name, a.json)?;
            Ok(Outcome::Done)
        }
        "delete" => {
            let name = one_arg(rest, "delete <name>")?;
            cmd_delete(&dir, &a, name, a.json)?;
            Ok(Outcome::Done)
        }
        "export" => {
            let name = one_arg(rest, "export <name>")?;
            cmd_export(&dir, &a, name, a.json)?;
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
         \x20   sessions | session list    list agent sessions\n\
         \x20   new <name>                 create a session\n\
         \x20   delete <name>              delete a session\n\
         \x20   export <name>              export session log to <data>/chats/\n\
         \n\
         FLAGS:\n\
         \x20   -c, --continue             resume most recent session (TUI + prompt)\n\
         \x20   --session <name>           use a named session\n\
         \x20   --data-dir <dir>           data dir (env CLI_AGENTS_HOME, default ~/cli-agents)\n\
         \x20   --json                     machine-readable output (list commands)\n\
         \x20   --                         treat all following args as the prompt\n\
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
            s.dir.display()
        );
    }
}

fn fmt_time(at: u64) -> String {
    chrono::DateTime::from_timestamp(at as i64, 0)
        .map(|d| d.format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_else(|| "—".into())
}

fn cmd_new(
    dir: &Path,
    a: &Args,
    name: &str,
    json: bool,
) -> Result<(), String> {
    let mut uc = build_uc(dir, a)?;
    if find_session(&uc, name).is_some() {
        return Err(format!("session already exists: {name}"));
    }
    let work = work_dir();
    uc.create(name, &work);
    if json {
        println!("{}", json!({"name": name, "dir": work}).to_string());
    } else {
        println!("created session '{name}'");
    }
    Ok(())
}

fn cmd_delete(dir: &Path, a: &Args, name: &str, json: bool) -> Result<(), String> {
    let mut uc = build_uc(dir, a)?;
    let idx = find_session(&uc, name)
        .ok_or_else(|| format!("session not found: {name}"))?;
    uc.select(idx);
    uc.delete_active();
    if json {
        println!("{}", json!({"deleted": name}).to_string());
    } else {
        println!("deleted session '{name}'");
    }
    Ok(())
}

fn cmd_export(dir: &Path, a: &Args, name: &str, json: bool) -> Result<(), String> {
    let mut uc = build_uc(dir, a)?;
    let idx = find_session(&uc, name)
        .ok_or_else(|| format!("session not found: {name}"))?;
    uc.select(idx);
    let path = uc.export_active(dir).map_err(|e| e.to_string())?;
    if json {
        println!("{}", json!({"name": name, "out": path}).to_string());
    } else {
        println!("exported {name} → {}", path.display());
    }
    Ok(())
}

/// Headless prompt — stream agent output to stdout, exit.
/// ACP deltas print as they arrive; permission prompts are auto-denied
/// (headless has no UI); the one-shot fallback prints its reply.
fn cmd_prompt(mut uc: AgentsUseCase<AgentManager>, prompt: &str) -> Result<(), String> {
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
                    // Headless: no UI — auto-deny permission prompts.
                    eprintln!(
                        "\x1b[33mapproval requested: {} — auto-denied (headless)\x1b[0m",
                        ap.title
                    );
                    let _ = ap.respond.send(None);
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
