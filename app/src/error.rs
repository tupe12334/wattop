//! Every failure the menu-bar app logs or shows. `Display` is the only place that words them.
//! The log line also carries `cause` and `path`, from `fields()`. See `log.rs`.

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
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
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
        })
    }
}

impl AppError {
    /// The context for the log, in order: `cause`, then `path`. Only the fields the variant has.
    pub fn fields(&self) -> Vec<(&'static str, String)> {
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
            | Self::BarText { cause } => (None, Some(cause)),
            Self::CliNotBundled | Self::NoHome | Self::SamplerStall => (None, None),
        };
        let mut fields = Vec::new();
        if let Some(cause) = cause {
            fields.push(("cause", cause.clone()));
        }
        if let Some(path) = path {
            fields.push(("path", path.display().to_string()));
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
        ];
        for (error, text) in cases {
            assert_eq!(error.to_string(), text);
        }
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
