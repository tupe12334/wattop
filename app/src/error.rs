//! Every failure the menu-bar app logs or shows. `Display` is the only place that words them.
//! The log line also carries `code()`, and the context from `fields()`. See `log.rs`.

use std::fmt;
use std::path::PathBuf;

#[derive(Debug, PartialEq, Eq)]
pub enum AppError {
    ConfigDir { cause: String },
    ReadPreset { path: PathBuf, cause: String },
    ParsePreset { path: PathBuf, cause: String },
    CreateDir { path: PathBuf, cause: String },
    SavePreset { path: PathBuf, cause: String },
    EncodePreset { cause: String },
    OpenDashboard { cause: String },
    DashboardExit { cause: String },
    LoginRead { cause: String },
    LoginSet { enable: bool, cause: String },
    SmcOpen { cause: String },
    Sample { cause: String },
    Restart { cause: String },
    SamplerStall,
    BarJson { cause: String },
    BarText { cause: String },
    CliNotBundled,
    NoHome,
    CliLink { path: PathBuf, cause: String },
    CliUnlink { path: PathBuf, cause: String },
    MenuPanic { action: String, cause: String },
}

/// Ends the menu's error text, once for all the errors above it.
const NEXT_STEP: &str = "Try again, or read wattop.log.\nNo electrons were harmed.";

/// The menu's error text: one line per error with its code, then the next step. Empty without errors.
pub fn menu_text(errors: &[&AppError]) -> String {
    if errors.is_empty() {
        return String::new();
    }
    let lines: String = errors
        .iter()
        .map(|e| format!("{e} [{}]\n", e.code()))
        .collect();
    lines + NEXT_STEP
}

/// The label of a menu action, as app/swift/StatusBar.swift shows it.
fn action_label(id: &str) -> &str {
    match id {
        "open" => "Open Terminal Dashboard",
        "login" => "Launch at Login",
        "install_cli" => "Install Command-Line Tool",
        "quit" => "Quit Wattop",
        _ if id.starts_with("preset:") => "Show in Menu Bar",
        _ => id,
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::ConfigDir { .. } => "cannot find the settings folder",
            Self::ReadPreset { .. } => "cannot read the saved view",
            Self::ParsePreset { .. } => "the saved view is not valid",
            Self::CreateDir { .. } => "cannot create the settings folder",
            Self::SavePreset { .. } => "cannot save the view",
            Self::EncodePreset { .. } => "cannot encode the view",
            Self::OpenDashboard { .. } => "cannot open the dashboard",
            Self::DashboardExit { .. } => "the dashboard script failed",
            Self::LoginRead { .. } => "cannot read launch at login",
            Self::LoginSet { enable: true, .. } => "cannot turn launch at login on",
            Self::LoginSet { enable: false, .. } => "cannot turn launch at login off",
            Self::SmcOpen { .. } => "cannot open the SMC sensors",
            Self::Sample { .. } => "cannot read the power",
            Self::Restart { .. } => "cannot restart the app, keeping the old process",
            Self::SamplerStall => "the sampler loop stalled, restarting the app",
            Self::BarJson { .. } => "cannot encode the menu bar view",
            Self::BarText { .. } => "cannot pass the menu bar view to Swift",
            Self::CliNotBundled => "the command-line tool is not bundled in this build",
            Self::NoHome => "HOME is not set",
            Self::CliLink { .. } => "cannot link the command-line tool",
            Self::CliUnlink { .. } => "cannot remove the old command-line link",
            Self::MenuPanic { action, .. } => {
                return write!(f, "{} stopped with an internal error", action_label(action));
            }
        };
        f.write_str(text)
    }
}

impl AppError {
    /// Names the failure in the log line and in the menu, so that the two can be matched.
    pub fn code(&self) -> &'static str {
        match self {
            Self::ConfigDir { .. } => "CONFIG_DIR",
            Self::ReadPreset { .. } => "READ_PRESET",
            Self::ParsePreset { .. } => "PARSE_PRESET",
            Self::CreateDir { .. } => "CREATE_DIR",
            Self::SavePreset { .. } => "SAVE_PRESET",
            Self::EncodePreset { .. } => "ENCODE_PRESET",
            Self::OpenDashboard { .. } => "OPEN_DASHBOARD",
            Self::DashboardExit { .. } => "DASHBOARD_EXIT",
            Self::LoginRead { .. } => "LOGIN_READ",
            Self::LoginSet { .. } => "LOGIN_SET",
            Self::SmcOpen { .. } => "SMC_OPEN",
            Self::Sample { .. } => "SAMPLE",
            Self::Restart { .. } => "RESTART",
            Self::SamplerStall => "SAMPLER_STALL",
            Self::BarJson { .. } => "BAR_JSON",
            Self::BarText { .. } => "BAR_TEXT",
            Self::CliNotBundled => "CLI_NOT_BUNDLED",
            Self::NoHome => "NO_HOME",
            Self::CliLink { .. } => "CLI_LINK",
            Self::CliUnlink { .. } => "CLI_UNLINK",
            Self::MenuPanic { .. } => "MENU_PANIC",
        }
    }

    /// The context for the log, in order: `cause`, then `path`, then `action`. Only the fields the variant has.
    pub fn fields(&self) -> Vec<(&'static str, String)> {
        let action = match self {
            Self::MenuPanic { action, .. } => Some(action),
            _ => None,
        };
        let (path, cause) = match self {
            Self::ReadPreset { path, cause }
            | Self::ParsePreset { path, cause }
            | Self::CreateDir { path, cause }
            | Self::SavePreset { path, cause }
            | Self::CliLink { path, cause }
            | Self::CliUnlink { path, cause } => (Some(path), Some(cause)),
            Self::LoginSet { cause, .. }
            | Self::ConfigDir { cause }
            | Self::EncodePreset { cause }
            | Self::OpenDashboard { cause }
            | Self::DashboardExit { cause }
            | Self::LoginRead { cause }
            | Self::SmcOpen { cause }
            | Self::Sample { cause }
            | Self::Restart { cause }
            | Self::BarJson { cause }
            | Self::BarText { cause }
            | Self::MenuPanic { cause, .. } => (None, Some(cause)),
            Self::CliNotBundled | Self::NoHome | Self::SamplerStall => (None, None),
        };
        let mut fields = Vec::new();
        if let Some(cause) = cause {
            fields.push(("cause", cause.clone()));
        }
        if let Some(path) = path {
            fields.push(("path", path.display().to_string()));
        }
        if let Some(action) = action {
            fields.push(("action", action.clone()));
        }
        fields
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_variant_has_its_message() {
        let cases = [
            (
                AppError::ConfigDir { cause: "x".into() },
                "cannot find the settings folder",
            ),
            (
                AppError::ReadPreset {
                    path: "p".into(),
                    cause: "x".into(),
                },
                "cannot read the saved view",
            ),
            (
                AppError::ParsePreset {
                    path: "p".into(),
                    cause: "x".into(),
                },
                "the saved view is not valid",
            ),
            (
                AppError::CreateDir {
                    path: "p".into(),
                    cause: "x".into(),
                },
                "cannot create the settings folder",
            ),
            (
                AppError::SavePreset {
                    path: "p".into(),
                    cause: "x".into(),
                },
                "cannot save the view",
            ),
            (
                AppError::EncodePreset { cause: "x".into() },
                "cannot encode the view",
            ),
            (
                AppError::OpenDashboard { cause: "x".into() },
                "cannot open the dashboard",
            ),
            (
                AppError::DashboardExit { cause: "x".into() },
                "the dashboard script failed",
            ),
            (
                AppError::LoginRead { cause: "x".into() },
                "cannot read launch at login",
            ),
            (
                AppError::LoginSet {
                    enable: true,
                    cause: "x".into(),
                },
                "cannot turn launch at login on",
            ),
            (
                AppError::LoginSet {
                    enable: false,
                    cause: "x".into(),
                },
                "cannot turn launch at login off",
            ),
            (
                AppError::SmcOpen { cause: "x".into() },
                "cannot open the SMC sensors",
            ),
            (
                AppError::Sample { cause: "x".into() },
                "cannot read the power",
            ),
            (
                AppError::Restart { cause: "x".into() },
                "cannot restart the app, keeping the old process",
            ),
            (
                AppError::SamplerStall,
                "the sampler loop stalled, restarting the app",
            ),
            (
                AppError::BarJson { cause: "x".into() },
                "cannot encode the menu bar view",
            ),
            (
                AppError::BarText { cause: "x".into() },
                "cannot pass the menu bar view to Swift",
            ),
            (
                AppError::CliNotBundled,
                "the command-line tool is not bundled in this build",
            ),
            (AppError::NoHome, "HOME is not set"),
            (
                AppError::CliLink {
                    path: "p".into(),
                    cause: "x".into(),
                },
                "cannot link the command-line tool",
            ),
            (
                AppError::CliUnlink {
                    path: "p".into(),
                    cause: "x".into(),
                },
                "cannot remove the old command-line link",
            ),
            (
                AppError::MenuPanic {
                    action: "preset:x".into(),
                    cause: "x".into(),
                },
                "Show in Menu Bar stopped with an internal error",
            ),
        ];
        for (error, text) in cases {
            assert_eq!(error.to_string(), text);
        }
    }

    #[test]
    fn menu_text_lists_each_error_and_one_next_step() {
        let read = AppError::LoginRead { cause: "x".into() };
        let panic = AppError::MenuPanic {
            action: "login".into(),
            cause: "x".into(),
        };
        assert_eq!(menu_text(&[]), "");
        assert_eq!(
            menu_text(&[&read]),
            "cannot read launch at login [LOGIN_READ]\nTry again, or read wattop.log.\nNo electrons were harmed."
        );
        assert_eq!(
            menu_text(&[&read, &panic]),
            "cannot read launch at login [LOGIN_READ]\nLaunch at Login stopped with an internal error [MENU_PANIC]\nTry again, or read wattop.log.\nNo electrons were harmed."
        );
    }

    #[test]
    fn fields_give_the_cause_then_the_path() {
        let e = AppError::SavePreset {
            path: "/a b/preset.json".into(),
            cause: "denied".into(),
        };
        assert_eq!(
            e.fields(),
            [
                ("cause", "denied".to_string()),
                ("path", "/a b/preset.json".to_string()),
            ]
        );
        assert_eq!(
            AppError::MenuPanic {
                action: "preset:x".into(),
                cause: "boom".into(),
            }
            .fields(),
            [
                ("cause", "boom".to_string()),
                ("action", "preset:x".to_string()),
            ]
        );
        assert!(AppError::NoHome.fields().is_empty());
        assert_eq!(
            AppError::Sample {
                cause: "no battery".into()
            }
            .fields(),
            [("cause", "no battery".to_string())]
        );
    }
}
