//! GitHub integration — shells out to `gh` CLI (auth, PRs, issues,
//! notifications). No token handling needed when `gh auth login` is done.

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use serde_json::Value;

use crate::shared::kernel::{Error, Result};

/// GitHub repo context for the current dir.
#[derive(Debug, Clone)]
pub struct Repo {
    /// `owner/name`.
    pub name: String,
    /// Default branch.
    pub branch: String,
    /// Star count.
    pub stars: u64,
    /// Fork count.
    pub forks: u64,
    /// Primary language.
    pub language: String,
    /// Description.
    pub description: String,
}

/// Auth + repo state.
#[derive(Debug, Default)]
pub struct Gh {
    /// `gh` available on PATH.
    pub available: bool,
    /// Logged in via `gh auth`.
    pub authed: bool,
    /// Detected repo (`gh repo view`).
    pub repo: Option<Repo>,
    /// Status line for the info pane.
    pub status: String,
}

impl Gh {
    /// Probe gh + auth + repo for `dir`.
    #[must_use]
    pub fn probe(dir: &Path) -> Self {
        let available = Command::new("gh")
            .arg("--version")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        let mut gh = Self {
            available,
            ..Self::default()
        };
        if !gh.available {
            gh.status = "gh CLI not found — install from cli.github.com".into();
            return gh;
        }
        gh.authed = run(dir, &["auth", "status"])
            .map(|o| o.status.success())
            .unwrap_or(false);
        if !gh.authed {
            gh.status = "not logged in — run `gh auth login`".into();
            return gh;
        }
        if let Ok(out) = run(
            dir,
            &["repo", "view", "--json", "nameWithOwner,defaultBranchRef,stargazerCount,forkCount,primaryLanguage,description"],
        ) {
            if let Ok(v) = serde_json::from_slice::<Value>(&out.stdout) {
                gh.repo = Some(Repo {
                    name: v["nameWithOwner"].as_str().unwrap_or("").to_string(),
                    branch: v["defaultBranchRef"]["name"]
                        .as_str()
                        .unwrap_or("main")
                        .to_string(),
                    stars: v["stargazerCount"].as_u64().unwrap_or(0),
                    forks: v["forkCount"].as_u64().unwrap_or(0),
                    language: v["primaryLanguage"]["name"]
                        .as_str()
                        .unwrap_or("")
                        .to_string(),
                    description: v["description"].as_str().unwrap_or("").to_string(),
                });
            }
        }
        gh.status = "ready".into();
        gh
    }

    /// Pull requests as display rows `(number, title, author, labels)`.
    pub fn open_web(&self, dir: &Path, kind: &str, number: u64) -> Result<()> {
        run(dir, &[kind, "view", &number.to_string(), "--web"]).map(|_| ())
    }
}

pub(super) fn run(dir: &Path, args: &[&str]) -> Result<std::process::Output> {
    run_timeout(dir, args, Duration::from_secs(30))
}

pub(super) fn run_timeout(
    dir: &Path,
    args: &[&str],
    timeout: Duration,
) -> Result<std::process::Output> {
    let mut child = Command::new("gh")
        .args(args)
        .current_dir(dir)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| Error::System(format!("gh spawn: {e}")))?;
    let deadline = std::time::Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if std::time::Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(80));
            }
            Ok(None) => {
                let _ = child.kill();
                return Err(Error::System("gh timeout".into()));
            }
            Err(e) => return Err(Error::System(e.to_string())),
        }
    }
    child
        .wait_with_output()
        .map_err(|e| Error::System(e.to_string()))
}

impl crate::application::ports::GithubOps for Gh {
    fn probe(&mut self, dir: &Path) {
        *self = Gh::probe(dir);
    }
    fn authed(&self) -> bool {
        self.authed
    }
    fn status(&self) -> &str {
        &self.status
    }
    fn repo_name(&self) -> Option<String> {
        self.repo.as_ref().map(|r| r.name.clone())
    }
    fn rows(&self, tab: usize, dir: &Path) -> Vec<(u64, String, String, String)> {
        match tab {
            0 => self.prs(dir).unwrap_or_default(),
            1 => self.issues(dir).unwrap_or_default(),
            2 => self
                .notifications()
                .unwrap_or_default()
                .into_iter()
                .map(|(repo, title, unread)| {
                    (
                        0,
                        format!("{}{} {}", if unread { "● " } else { "  " }, repo, title),
                        String::new(),
                        String::new(),
                    )
                })
                .collect(),
            3 => self
                .runs(dir)
                .unwrap_or_default()
                .into_iter()
                .map(|(wf, title, status, branch)| {
                    (
                        0,
                        format!("{title} [{status}]"),
                        format!("{wf} · {branch}"),
                        String::new(),
                    )
                })
                .collect(),
            4 => self
                .releases(dir)
                .unwrap_or_default()
                .into_iter()
                .map(|(tag, name, date)| (0, format!("{tag} {name}"), String::new(), date))
                .collect(),
            5 => self
                .commits(dir)
                .unwrap_or_default()
                .into_iter()
                .map(|(sha, msg, author, date)| (0, format!("{sha} {msg}"), author, date))
                .collect(),
            _ => self
                .repo
                .as_ref()
                .map(|r| {
                    vec![
                        (
                            0,
                            format!("{} — {}", r.name, r.description),
                            String::new(),
                            String::new(),
                        ),
                        (
                            0,
                            format!("branch: {}", r.branch),
                            String::new(),
                            String::new(),
                        ),
                        (
                            0,
                            format!("stars: {}  forks: {}", r.stars, r.forks),
                            String::new(),
                            String::new(),
                        ),
                        (
                            0,
                            format!("language: {}", r.language),
                            String::new(),
                            String::new(),
                        ),
                    ]
                })
                .unwrap_or_default(),
        }
    }
    fn open_web(&self, dir: &Path, kind: &str, number: u64) -> Result<()> {
        Gh::open_web(self, dir, kind, number)
    }
}
