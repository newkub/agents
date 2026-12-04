//! Pure domain operations over [`FileEntry`] lists.

use std::cmp::Ordering;
use std::path::Path;

use super::models::{FileEntry, FileKind, SortBy, SortOrder, SortSpec};

/// Sort `entries` in place.
///
/// Directories always group before non-directories; `SortBy::Kind` sorts by
/// the full kind rank, other keys apply `spec.order` to the key only
/// (dir grouping and name tiebreak stay stable).
pub fn sort_entries(entries: &mut [FileEntry], spec: &SortSpec) {
    let apply = |ord: Ordering| match spec.order {
        SortOrder::Asc => ord,
        SortOrder::Desc => ord.reverse(),
    };
    let rank = |e: &FileEntry| e.kind.rank();
    entries.sort_by(|a, b| {
        rank(a)
            .cmp(&rank(b))
            .then_with(|| match spec.by {
                SortBy::Kind => Ordering::Equal,
                SortBy::Name => apply(cmp_name(a, b)),
                SortBy::Size => apply(a.size.cmp(&b.size)),
                SortBy::Modified => apply(a.modified.cmp(&b.modified)),
            })
            .then_with(|| cmp_name(a, b))
    });
}

fn cmp_name(a: &FileEntry, b: &FileEntry) -> Ordering {
    a.name.to_lowercase().cmp(&b.name.to_lowercase())
}

/// Indices of entries whose name fuzzy-matches `query`, best score first.
///
/// Score = number of skipped characters between matched chars (lower is
/// better); `None` means the query is not a subsequence of the name.
/// Returns every index when `query` is blank.
#[must_use]
pub fn filter_indices<'a>(entries: &'a [FileEntry], query: &str) -> Vec<(&'a FileEntry, usize)> {
    if query.trim().is_empty() {
        return entries.iter().enumerate().map(|(i, e)| (e, i)).collect();
    }
    let mut scored: Vec<(&FileEntry, usize, usize)> = entries
        .iter()
        .enumerate()
        .filter_map(|(i, e)| fuzzy_score(query, &e.name).map(|s| (e, i, s)))
        .collect();
    scored.sort_by_key(|(_, _, score)| *score);
    scored.into_iter().map(|(e, i, _)| (e, i)).collect()
}

/// Subsequence fuzzy score — lower is better, `None` = no match.
#[must_use]
fn fuzzy_score(query: &str, text: &str) -> Option<usize> {
    let query: Vec<char> = query.to_lowercase().chars().collect();
    let text: Vec<char> = text.to_lowercase().chars().collect();
    if query.is_empty() {
        return Some(0);
    }
    let (mut q, mut score, mut last) = (0usize, 0usize, 0usize);
    for (i, c) in text.iter().enumerate() {
        if q < query.len() && c == &query[q] {
            score += if q == 0 {
                i
            } else {
                i.saturating_sub(last + 1)
            };
            last = i;
            q += 1;
        }
    }
    (q == query.len()).then_some(score)
}

/// Human-readable byte size: `0 B`, `512 B`, `1.4 KB`, `2.0 MB`, ...
#[must_use]
pub fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if value >= 100.0 {
        format!("{value:.0} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// Relative timestamp for the list column: `now`, `5m ago`, `3h ago`,
/// `2d ago`, then falls back to `YYYY-MM-DD`.
#[must_use]
pub fn format_relative(mtime: std::time::SystemTime) -> String {
    let Ok(elapsed) = mtime.elapsed() else {
        return "future".to_string();
    };
    let secs = elapsed.as_secs();
    if secs < 60 {
        "now".to_string()
    } else if secs < 3600 {
        format!("{}m ago", secs / 60)
    } else if secs < 86_400 {
        format!("{}h ago", secs / 3600)
    } else if secs < 86_400 * 30 {
        format!("{}d ago", secs / 86_400)
    } else {
        chrono::DateTime::<chrono::Local>::from(mtime)
            .format("%Y-%m-%d")
            .to_string()
    }
}

/// Display suffix for an entry name: `/` for dirs, `@` for symlinks.
#[must_use]
pub const fn name_suffix(entry: &FileEntry) -> &'static str {
    match entry.kind {
        FileKind::Dir => "/",
        FileKind::Symlink => "@",
        _ => "",
    }
}

/// Suggested name for a new entry inside `dir` that does not collide:
/// `name`, `name (1)`, `name (2)`, ... splitting off the extension.
#[must_use]
pub fn unique_name(dir: &Path, name: &str) -> String {
    if !dir.join(name).exists() {
        return name.to_string();
    }
    let (stem, ext) = split_name_ext(name);
    for i in 1..1000 {
        let next = if ext.is_empty() {
            format!("{stem} ({i})")
        } else {
            format!("{stem} ({i}).{ext}")
        };
        if !dir.join(&next).exists() {
            return next;
        }
    }
    format!("{stem}-copy")
}

/// Expand a rename pattern over `(path, file_name)` items → `(from, to)`
/// pairs. Tokens: `{name}` full name, `{stem}` name w/o last ext,
/// `{ext}` ext w/o dot, `{n}` 1-based index. Literal text is kept.
#[must_use]
pub fn rename_plan(
    pattern: &str,
    items: &[(std::path::PathBuf, String)],
) -> Vec<(std::path::PathBuf, std::path::PathBuf)> {
    items
        .iter()
        .enumerate()
        .map(|(i, (path, name))| {
            let (stem, ext) = split_name_ext(name);
            let new = pattern
                .replace("{name}", name)
                .replace("{stem}", &stem)
                .replace("{ext}", &ext)
                .replace("{n}", &(i + 1).to_string());
            (path.clone(), path.with_file_name(new))
        })
        .collect()
}

fn split_name_ext(name: &str) -> (String, String) {
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => (stem.to_string(), ext.to_string()),
        _ => (name.to_string(), String::new()),
    }
}
