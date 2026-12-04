//! [`Previewer`] adapter — text, markdown flag, image dimensions, binary.

use std::fs::File;
use std::io::{BufRead, BufReader, Read};

use crate::application::ports::{Preview, Previewer};
use crate::domain::models::FileEntry;
use crate::shared::kernel::{Error, Result};

/// Max bytes read for a text preview.
const MAX_BYTES: u64 = 64 * 1024;
/// Max lines kept for a text preview.
const MAX_LINES: usize = 400;
/// Bytes sampled to detect binary content.
const SNIFF_BYTES: usize = 8192;

/// Filesystem-backed previewer.
#[derive(Debug, Default, Clone, Copy)]
pub struct PreviewAdapter;

impl PreviewAdapter {
    /// Create the previewer.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl Previewer for PreviewAdapter {
    fn preview(&self, entry: &FileEntry) -> Result<Preview> {
        if entry.is_dir() {
            let mut children: Vec<(bool, String)> = std::fs::read_dir(&entry.path)
                .map(|rd| {
                    rd.filter_map(std::result::Result::ok)
                        .map(|e| {
                            let name = e.file_name().to_string_lossy().into_owned();
                            let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
                            (is_dir, name)
                        })
                        .collect()
                })
                .unwrap_or_default();
            children.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
            let entries = children.len();
            let children = children.into_iter().take(200).map(|(_, n)| n).collect();
            return Ok(Preview::Dir { entries, children });
        }
        if is_image(&entry.name) {
            return image_preview(entry);
        }
        text_preview(entry)
    }
}

fn text_preview(entry: &FileEntry) -> Result<Preview> {
    let file = File::open(&entry.path)
        .map_err(|e| Error::Preview(format!("{}: {e}", entry.path.display())))?;
    let mut reader = BufReader::new(file);

    // Sniff for binary content (NUL byte in the first chunk).
    let mut sniff = vec![0u8; SNIFF_BYTES];
    let n = reader.read(&mut sniff).unwrap_or(0);
    if sniff[..n].contains(&0) {
        return Ok(Preview::Binary { bytes: entry.size });
    }

    let mut lines = Vec::with_capacity(MAX_LINES);
    let mut truncated = false;
    let mut bytes_read = n as u64;
    // First chunk already read — decode it plus continue with BufRead.
    let head = String::from_utf8_lossy(&sniff[..n]).into_owned();
    for line in head.lines() {
        push_line(&mut lines, &mut truncated, line);
    }
    for line in reader.lines() {
        if bytes_read >= MAX_BYTES || lines.len() >= MAX_LINES {
            truncated = true;
            break;
        }
        match line {
            Ok(l) => {
                bytes_read += l.len() as u64;
                push_line(&mut lines, &mut truncated, &l);
            }
            Err(_) => break,
        }
    }
    Ok(Preview::Text {
        lines,
        truncated,
        is_markdown: is_markdown(&entry.name),
    })
}

fn push_line(lines: &mut Vec<String>, truncated: &mut bool, line: &str) {
    if lines.len() >= MAX_LINES {
        *truncated = true;
        return;
    }
    lines.push(line.to_string());
}

fn image_preview(entry: &FileEntry) -> Result<Preview> {
    imagesize::size(&entry.path).map_or(Ok(Preview::Binary { bytes: entry.size }), |dim| {
        Ok(Preview::Image {
            width: dim.width as u32,
            height: dim.height as u32,
            bytes: entry.size,
        })
    })
}

fn is_image(name: &str) -> bool {
    matches!(
        name.rsplit('.').next().map(str::to_lowercase).as_deref(),
        Some("png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "ico" | "tga" | "svg")
    )
}

fn is_markdown(name: &str) -> bool {
    matches!(
        name.rsplit('.').next().map(str::to_lowercase).as_deref(),
        Some("md" | "markdown" | "mdx")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_and_image_detection() {
        assert!(is_markdown("README.md"));
        assert!(is_markdown("CHANGELOG.markdown"));
        assert!(!is_markdown("main.rs"));
        assert!(is_image("photo.PNG"));
        assert!(!is_image("archive.zip"));
    }
}
