use std::path::{Path, PathBuf};

const HARMLESS: &str = if cfg!(windows) {
    "/\\._-+:"
} else {
    "/._-+:,@%="
};

pub fn quote_path(path: &Path) -> String {
    let text = path.to_string_lossy();
    let plain = |c: char| c.is_alphanumeric() || HARMLESS.contains(c);
    if !text.is_empty() && text.chars().all(plain) {
        return text.into_owned();
    }
    quoted(&text)
}

#[cfg(not(windows))]
fn quoted(text: &str) -> String {
    let expands = |c: char| c.is_control() || "\"$`\\!".contains(c);
    match text.contains(expands) {
        true => format!("'{}'", text.replace('\'', "'\\''")),
        false => format!("\"{text}\""),
    }
}

#[cfg(windows)]
fn quoted(text: &str) -> String {
    let mut quoted = String::from('"');
    for c in text.chars() {
        if "$`\"\u{201c}\u{201d}\u{201e}".contains(c) {
            quoted.push('`');
        }
        quoted.push(c);
    }
    quoted + "\""
}

pub fn join_paths(paths: &[PathBuf]) -> String {
    let quoted: Vec<String> = paths.iter().map(|path| quote_path(path)).collect();
    quoted.join(" ")
}
