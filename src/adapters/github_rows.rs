//! GitHub row fetchers — `gh` CLI wrappers split from `github.rs`.

use std::path::Path;
use std::time::Duration;

use serde_json::Value;

use crate::shared::kernel::{Error, Result};

use super::github::Gh;

impl Gh {
    pub fn prs(&self, dir: &Path) -> Result<Vec<(u64, String, String, String)>> {
        let out = super::github::run(
            dir,
            &[
                "pr",
                "list",
                "--state",
                "open",
                "--limit",
                "30",
                "--json",
                "number,title,author,labels,isDraft",
            ],
        )?;
        let v: Value = serde_json::from_slice(&out.stdout)
            .map_err(|e| Error::System(format!("gh json: {e}")))?;
        Ok(v.as_array()
            .map(|a| {
                a.iter()
                    .map(|p| {
                        let labels = p["labels"]
                            .as_array()
                            .map(|ls| {
                                ls.iter()
                                    .filter_map(|l| l["name"].as_str())
                                    .collect::<Vec<_>>()
                                    .join(",")
                            })
                            .unwrap_or_default();
                        (
                            p["number"].as_u64().unwrap_or(0),
                            format!(
                                "{}{}",
                                if p["isDraft"].as_bool().unwrap_or(false) {
                                    "[draft] "
                                } else {
                                    ""
                                },
                                p["title"].as_str().unwrap_or("")
                            ),
                            p["author"]["login"].as_str().unwrap_or("").to_string(),
                            labels,
                        )
                    })
                    .collect()
            })
            .unwrap_or_default())
    }

    /// Issues as display rows `(number, title, author, labels)`.
    pub fn issues(&self, dir: &Path) -> Result<Vec<(u64, String, String, String)>> {
        let out = super::github::run(
            dir,
            &[
                "issue",
                "list",
                "--state",
                "open",
                "--limit",
                "30",
                "--json",
                "number,title,author,labels",
            ],
        )?;
        let v: Value = serde_json::from_slice(&out.stdout)
            .map_err(|e| Error::System(format!("gh json: {e}")))?;
        Ok(v.as_array()
            .map(|a| {
                a.iter()
                    .map(|p| {
                        let labels = p["labels"]
                            .as_array()
                            .map(|ls| {
                                ls.iter()
                                    .filter_map(|l| l["name"].as_str())
                                    .collect::<Vec<_>>()
                                    .join(",")
                            })
                            .unwrap_or_default();
                        (
                            p["number"].as_u64().unwrap_or(0),
                            p["title"].as_str().unwrap_or("").to_string(),
                            p["author"]["login"].as_str().unwrap_or("").to_string(),
                            labels,
                        )
                    })
                    .collect()
            })
            .unwrap_or_default())
    }

    /// Notifications as display rows `(repo, title, unread)`.
    pub fn notifications(&self) -> Result<Vec<(String, String, bool)>> {
        let out = super::github::run_timeout(
            Path::new("."),
            &["api", "notifications", "--paginate", "-q", ".[:30]"],
            Duration::from_secs(20),
        )?;
        let v: Value = serde_json::from_slice(&out.stdout)
            .map_err(|e| Error::System(format!("gh json: {e}")))?;
        Ok(v.as_array()
            .map(|a| {
                a.iter()
                    .map(|n| {
                        (
                            n["repository"]["full_name"]
                                .as_str()
                                .unwrap_or("")
                                .to_string(),
                            n["subject"]["title"].as_str().unwrap_or("").to_string(),
                            !n["unread"].as_bool().unwrap_or(false),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default())
    }

    /// Workflow runs → `(workflow, title, status, branch)`.
    pub fn runs(&self, dir: &Path) -> Result<Vec<(String, String, String, String)>> {
        let out = super::github::run(
            dir,
            &[
                "run",
                "list",
                "--limit",
                "20",
                "--json",
                "displayTitle,status,conclusion,workflowName,headBranch",
            ],
        )?;
        let v: Value = serde_json::from_slice(&out.stdout)
            .map_err(|e| Error::System(format!("gh json: {e}")))?;
        Ok(v.as_array()
            .map(|a| {
                a.iter()
                    .map(|r| {
                        let status = r["status"].as_str().unwrap_or("");
                        let concl = r["conclusion"].as_str().unwrap_or("");
                        (
                            r["workflowName"].as_str().unwrap_or("").to_string(),
                            r["displayTitle"].as_str().unwrap_or("").to_string(),
                            if concl.is_empty() {
                                status.into()
                            } else {
                                concl.into()
                            },
                            r["headBranch"].as_str().unwrap_or("").to_string(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default())
    }

    /// Releases → `(tag, name, date)`.
    pub fn releases(&self, dir: &Path) -> Result<Vec<(String, String, String)>> {
        let out = super::github::run(
            dir,
            &[
                "release",
                "list",
                "--limit",
                "20",
                "--json",
                "tagName,name,publishedAt,isDraft",
            ],
        )?;
        let v: Value = serde_json::from_slice(&out.stdout)
            .map_err(|e| Error::System(format!("gh json: {e}")))?;
        Ok(v.as_array()
            .map(|a| {
                a.iter()
                    .map(|r| {
                        (
                            r["tagName"].as_str().unwrap_or("").to_string(),
                            format!(
                                "{}{}",
                                if r["isDraft"].as_bool().unwrap_or(false) {
                                    "[draft] "
                                } else {
                                    ""
                                },
                                r["name"].as_str().unwrap_or("")
                            ),
                            r["publishedAt"]
                                .as_str()
                                .unwrap_or("")
                                .chars()
                                .take(10)
                                .collect(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default())
    }

    /// Recent commits → `(sha, message, author, date)`.
    pub fn commits(&self, dir: &Path) -> Result<Vec<(String, String, String, String)>> {
        let out = super::github::run(
            dir,
            &[
                "api",
                "repos/{owner}/{repo}/commits?per_page=30",
                "-q",
                r#".[].{sha: .sha[0:7], msg: .commit.message | split("
")[0], author: .commit.author.name, date: .commit.author.date}"#,
            ],
        )?;
        let v: Value = serde_json::from_slice(&out.stdout)
            .map_err(|e| Error::System(format!("gh json: {e}")))?;
        Ok(v.as_array()
            .map(|a| {
                a.iter()
                    .map(|c| {
                        (
                            c["sha"].as_str().unwrap_or("").to_string(),
                            c["msg"].as_str().unwrap_or("").to_string(),
                            c["author"].as_str().unwrap_or("").to_string(),
                            c["date"].as_str().unwrap_or("").chars().take(10).collect(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default())
    }
}
