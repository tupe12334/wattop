//! Leveled log lines on stderr, one per failure:
//! `level=error app=wattop code=SAVE_PRESET msg="cannot save the view" cause="denied" path="/x/preset.json"`.
//! Values are quoted and escaped with `{:?}`. Each line also goes to the log file, if one is set.
//! A Finder or login launch has no terminal, so the file is the only place to read the cause.

use crate::error::AppError;
use std::fs::OpenOptions;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Set once at launch, from the app config folder.
static FILE: OnceLock<PathBuf> = OnceLock::new();

pub fn set_file(path: PathBuf) {
    let _ = FILE.set(path);
}

pub fn error(e: &AppError) {
    write(&line("error", e));
}

pub fn warn(e: &AppError) {
    write(&line("warn", e));
}

fn write(text: &str) {
    eprintln!("{text}");
    if let Some(path) = FILE.get() {
        // The log must not stop the app, so a failed write is dropped here.
        let _ = append(path, text);
    }
}

fn append(path: &Path, text: &str) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(file, "{text}")
}

/// Logs `e` at error level, unless `seen` holds the same line from the last call. A repeat of
/// one failure stays quiet, and a different failure logs. Clear `seen` after a success.
pub fn error_once(seen: &mut Option<String>, e: &AppError) {
    let text = line("error", e);
    if is_new(seen, &text) {
        write(&text);
    }
}

/// True when `text` differs from the last one. Remembers `text` as the last one.
fn is_new(seen: &mut Option<String>, text: &str) -> bool {
    if seen.as_deref() == Some(text) {
        return false;
    }
    *seen = Some(text.to_string());
    true
}

fn line(level: &str, e: &AppError) -> String {
    let fields: String = e
        .fields()
        .iter()
        .map(|(key, value)| format!(" {key}={value:?}"))
        .collect();
    format!(
        "level={level} app=wattop code={} msg={:?}{fields}",
        e.code(),
        e.to_string()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_has_level_message_and_quoted_fields() {
        let e = AppError::SavePreset {
            path: "/Users/me/Application Support/preset.json".into(),
            cause: "denied \"x\"\nnext".into(),
        };
        assert_eq!(
            line("error", &e),
            r#"level=error app=wattop code=SAVE_PRESET msg="cannot save the view" cause="denied \"x\"\nnext" path="/Users/me/Application Support/preset.json""#
        );
    }

    #[test]
    fn line_without_fields_ends_at_the_message() {
        assert_eq!(
            line("warn", &AppError::NoHome),
            r#"level=warn app=wattop code=NO_HOME msg="HOME is not set""#
        );
    }

    #[test]
    fn append_adds_one_line_per_call() {
        let dir = std::env::temp_dir().join(format!("wattop-log-test-{}", std::process::id()));
        let path = dir.join("wattop.log");
        append(&path, "first").unwrap();
        append(&path, "second").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "first\nsecond\n");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_repeat_is_not_new_and_a_change_is_new() {
        let mut seen = None;
        let first = line(
            "error",
            &AppError::Sample {
                cause: "no battery".into(),
            },
        );
        let second = line(
            "error",
            &AppError::Sample {
                cause: "no sensor".into(),
            },
        );
        assert!(is_new(&mut seen, &first));
        assert!(!is_new(&mut seen, &first));
        assert!(is_new(&mut seen, &second));
        assert_eq!(seen.as_deref(), Some(second.as_str()));
    }
}
