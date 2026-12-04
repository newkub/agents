//! Pure outline extractors for the inspector pane — markdown headings,
//! top-level JSON keys, code symbols. No I/O, unit-testable.

/// Extract markdown headings (`#`..`######`) as `(level, text)` pairs.
#[must_use]
pub fn md_outline(lines: &[String]) -> Vec<(usize, String)> {
    lines
        .iter()
        .filter_map(|l| {
            let t = l.trim_start_matches(' ').trim_start_matches('\t');
            let level = t.chars().take_while(|c| *c == '#').count();
            if (1..=6).contains(&level) && t[level..].starts_with(' ') {
                Some((level, t[level..].trim().to_string()))
            } else {
                None
            }
        })
        .collect()
}

/// Extract top-level JSON keys (depth-1 `"key":`) — naive scanner,
/// good enough for an outline; no serde dep.
#[must_use]
pub fn json_keys(content: &str) -> Vec<String> {
    let mut keys = vec![];
    let mut depth = 0i32;
    let mut in_str = false;
    let mut esc = false;
    let mut key_start = None;
    let chars: Vec<char> = content.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if in_str {
            if esc {
                esc = false;
            } else if c == '\\' {
                esc = true;
            } else if c == '"' {
                in_str = false;
                if let Some(start) = key_start.take() {
                    let candidate: String = chars[start..i].iter().collect();
                    let mut j = i + 1;
                    while j < chars.len() && chars[j].is_whitespace() {
                        j += 1;
                    }
                    if j < chars.len() && chars[j] == ':' && depth == 1 {
                        keys.push(candidate);
                    }
                }
            }
        } else {
            match c {
                '{' | '[' => depth += 1,
                '}' | ']' => depth -= 1,
                '"' => {
                    in_str = true;
                    key_start = Some(i + 1);
                }
                _ => {}
            }
        }
        i += 1;
    }
    keys.truncate(60);
    keys
}

/// Naive symbol scan — `fn|struct|class|impl|trait|interface|enum|def|func`
/// definitions as `(kind, name)` for the Symbols section.
#[must_use]
pub fn code_symbols(lines: &[String]) -> Vec<(String, String)> {
    let mut out = vec![];
    for line in lines.iter().take(400) {
        let t = line.trim_start();
        for kw in [
            "fn ",
            "struct ",
            "enum ",
            "impl ",
            "trait ",
            "class ",
            "interface ",
            "def ",
            "func ",
        ] {
            if let Some(rest) = t.strip_prefix(kw) {
                let name: String = rest
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                if !name.is_empty() {
                    out.push((kw.trim().to_string(), name));
                }
                break;
            }
        }
        if out.len() >= 60 {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn md_outline_levels() {
        let lines = vec![
            "# Title".to_string(),
            "text".to_string(),
            "## Section".to_string(),
            "### Sub".to_string(),
        ];
        let out = md_outline(&lines);
        assert_eq!(out.len(), 3);
        assert_eq!(out[0], (1, "Title".into()));
        assert_eq!(out[2], (3, "Sub".into()));
    }

    #[test]
    fn json_keys_top_level_only() {
        let content = r#"{"a":1,"nested":{"b":2},"c":[3]}"#;
        let keys = json_keys(content);
        assert_eq!(keys, vec!["a", "nested", "c"]);
    }

    #[test]
    fn code_symbols_finds_defs() {
        let lines = vec!["fn main() {}".to_string(), "struct Foo;".to_string()];
        let syms = code_symbols(&lines);
        assert!(syms.iter().any(|(k, n)| k == "fn" && n == "main"));
        assert!(syms.iter().any(|(k, n)| k == "struct" && n == "Foo"));
    }
}
