//! Domain operation tests — pure functions, no I/O beyond temp dirs.

use super::models::{FileEntry, FileKind, SortBy, SortOrder, SortSpec};
use super::operations::{filter_indices, format_size, name_suffix, sort_entries, unique_name};
use std::path::PathBuf;

fn entry(name: &str, kind: FileKind) -> FileEntry {
    FileEntry {
        name: name.to_string(),
        path: PathBuf::from(name),
        kind,
        size: 0,
        modified: None,
        is_hidden: name.starts_with('.'),
    }
}

#[test]
fn sort_dirs_first_then_name() {
    let mut v = vec![
        entry("zeta.txt", FileKind::File),
        entry("beta", FileKind::Dir),
        entry("Alpha.txt", FileKind::File),
    ];
    sort_entries(&mut v, &SortSpec::default());
    let names: Vec<_> = v.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["beta", "Alpha.txt", "zeta.txt"]);
}

#[test]
fn sort_by_size_respects_order() {
    let mut a = entry("a", FileKind::File);
    a.size = 10;
    let mut b = entry("b", FileKind::File);
    b.size = 99;
    let mut v = vec![a, b];
    sort_entries(
        &mut v,
        &SortSpec {
            by: SortBy::Size,
            order: SortOrder::Desc,
        },
    );
    assert_eq!(v[0].name, "b");
}

#[test]
fn filter_is_case_insensitive_subsequence() {
    let v = vec![
        entry("README.md", FileKind::File),
        entry("src", FileKind::Dir),
    ];
    let hits = filter_indices(&v, "read");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].0.name, "README.md");
    assert_eq!(filter_indices(&v, "").len(), 2);
    assert!(filter_indices(&v, "zzz").is_empty());
}

#[test]
fn format_size_scales() {
    assert_eq!(format_size(0), "0 B");
    assert_eq!(format_size(512), "512 B");
    assert_eq!(format_size(1536), "1.5 KB");
    assert_eq!(format_size(5 * 1024 * 1024), "5.0 MB");
}

#[test]
fn suffix_marks_dirs_and_links() {
    assert_eq!(name_suffix(&entry("d", FileKind::Dir)), "/");
    assert_eq!(name_suffix(&entry("l", FileKind::Symlink)), "@");
    assert_eq!(name_suffix(&entry("f", FileKind::File)), "");
}

#[test]
fn unique_name_avoids_collision() {
    let dir = std::env::temp_dir().join(format!("tui-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("note.txt"), "x").unwrap();
    assert_eq!(unique_name(&dir, "fresh.txt"), "fresh.txt");
    assert_eq!(unique_name(&dir, "note.txt"), "note (1).txt");
    let _ = std::fs::remove_dir_all(&dir);
}
