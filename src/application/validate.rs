//! Input validation — pure rules shared by usecases before persisting.
//! (Crate `validator` unavailable offline; these cover our actual inputs.)

/// Max lengths for user-supplied names.
pub const MAX_NAME: usize = 80;
pub const MAX_TITLE: usize = 200;

/// A validated short name (file/note/session/tool): non-empty, no path
/// separators or control chars, within [`MAX_NAME`].
pub fn name(raw: &str) -> Result<String, String> {
    let t = raw.trim();
    if t.is_empty() {
        return Err("name is empty".into());
    }
    if t.chars().count() > MAX_NAME {
        return Err(format!("name too long (max {MAX_NAME})"));
    }
    if t.chars().any(|c| {
        c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
    }) {
        return Err("name contains invalid characters".into());
    }
    Ok(t.to_string())
}

/// Task title: non-empty, trimmed, capped at [`MAX_TITLE`].
pub fn title(raw: &str) -> Result<String, String> {
    let t = raw.trim();
    if t.is_empty() {
        return Err("title is empty".into());
    }
    if t.chars().count() > MAX_TITLE {
        return Err(format!("title too long (max {MAX_TITLE})"));
    }
    Ok(t.to_string())
}

/// Setting key: dotted lowercase identifier (`files.show_hidden`).
pub fn setting_key(raw: &str) -> Result<String, String> {
    let t = raw.trim();
    let ok = !t.is_empty()
        && t.chars().all(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '_' || c == '-'
        });
    if ok {
        Ok(t.to_string())
    } else {
        Err("invalid setting key".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_rules() {
        assert!(name("my file.md").is_ok());
        assert!(name("").is_err());
        assert!(name("a/b").is_err());
        assert!(name("a\\b").is_err());
        assert!(name(&"x".repeat(MAX_NAME + 1)).is_err());
    }

    #[test]
    fn title_and_key() {
        assert!(title("  fix bug  ").unwrap() == "fix bug");
        assert!(title("").is_err());
        assert!(setting_key("files.show_hidden").is_ok());
        assert!(setting_key("Bad Key").is_err());
    }
}
