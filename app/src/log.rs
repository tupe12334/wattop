//! Leveled log lines on stderr, one per failure:
//! `level=error app=wattop msg="cannot save the view" cause="denied" path="/x/preset.json"`.
//! Values are quoted and escaped with `{:?}`.

use crate::error::AppError;

pub fn error(e: &AppError) {
    eprintln!("{}", line("error", e));
}

pub fn warn(e: &AppError) {
    eprintln!("{}", line("warn", e));
}

/// Logs `e` at error level, unless `seen` holds the same line from the last call. A repeat of
/// one failure stays quiet, and a different failure logs. Clear `seen` after a success.
pub fn error_once(seen: &mut Option<String>, e: &AppError) {
    let text = line("error", e);
    if is_new(seen, &text) {
        eprintln!("{text}");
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
    format!("level={level} app=wattop msg={:?}{fields}", e.to_string())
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
            r#"level=error app=wattop msg="cannot save the view" cause="denied \"x\"\nnext" path="/Users/me/Application Support/preset.json""#
        );
    }

    #[test]
    fn line_without_fields_ends_at_the_message() {
        assert_eq!(
            line("warn", &AppError::NoHome),
            r#"level=warn app=wattop msg="HOME is not set""#
        );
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
