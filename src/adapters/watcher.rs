//! Filesystem watcher — std-only polling scanner (no deps).
//! A background thread snapshots `(path, mtime, len)` every ~1.5s and
//! sets a dirty flag on change; the event loop calls `take_dirty()`
//! each tick to trigger `reload()`.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const SKIP: &[&str] = &[".git", "target", "node_modules", ".tui"];

/// Recursive snapshot of file mtimes+sizes under `root`.
fn snapshot(root: &std::path::Path) -> HashMap<PathBuf, (u64, u64)> {
    let mut out = HashMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in rd.flatten().take(5000) {
            let p = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            if SKIP.contains(&name.as_str()) {
                continue;
            }
            let Ok(md) = e.metadata() else { continue };
            if md.is_dir() {
                stack.push(p);
            } else if md.is_file() {
                let mtime = md
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                out.insert(p, (mtime, md.len()));
            }
        }
    }
    out
}

/// Watches `root`; `take_dirty()` reports changes since last call.
pub struct Watcher {
    dirty: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
}

impl Watcher {
    /// Start polling `root` every 1.5s.
    #[must_use]
    pub fn watch(root: PathBuf) -> Option<Self> {
        let dirty = Arc::new(AtomicBool::new(false));
        let stop = Arc::new(AtomicBool::new(false));
        let (d, s) = (dirty.clone(), stop.clone());
        std::thread::spawn(move || {
            let mut prev = snapshot(&root);
            while !s.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(1500));
                let cur = snapshot(&root);
                if cur != prev {
                    prev = cur;
                    d.store(true, Ordering::Relaxed);
                }
            }
        });
        Some(Self { dirty, stop })
    }

    /// `true` once since last call (clears the flag).
    pub fn take_dirty(&self) -> bool {
        self.dirty.swap(false, Ordering::Relaxed)
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = Instant::now();
    }
}
