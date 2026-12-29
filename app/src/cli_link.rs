//! Links the `wattop` CLI bundled in the app into ~/.local/bin.

use crate::error::AppError;
use crate::log;
use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

/// The `wattop` binary that the bundle ships next to the app executable.
pub fn bundled_cli() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()?
        .parent()?
        .join("wattop")
        .canonicalize()
        .ok()
}

/// Symlinks ~/.local/bin/wattop to the bundled CLI. Returns the text for the menu info line.
/// A failure logs its cause, and the line shows its short message.
pub fn install() -> String {
    let Some(src) = bundled_cli() else {
        return report(AppError::CliNotBundled);
    };
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return report(AppError::NoHome);
    };
    let bin = home.join(".local/bin");
    let dest = bin.join("wattop");
    match link(&src, &bin, &dest) {
        Ok(()) if on_path(&bin) => "CLI linked at ~/.local/bin/wattop".into(),
        Ok(()) => "CLI linked; ~/.local/bin is not on PATH".into(),
        Err(e) => report(e),
    }
}

/// Logs the failure, and returns its message for the menu. A link failure adds the OS reason.
fn report(e: AppError) -> String {
    log::error(&e);
    match &e {
        AppError::CliLink { cause, .. } => format!("{e}: {cause}"),
        _ => e.to_string(),
    }
}

fn link(src: &Path, bin: &Path, dest: &Path) -> Result<(), AppError> {
    fs::create_dir_all(bin).map_err(|e| AppError::CliLink {
        path: bin.into(),
        cause: e.to_string(),
    })?;
    // A missing old link is normal. Any other failure to remove it is logged, and linking goes on.
    match fs::remove_file(dest) {
        Ok(()) => {}
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => log::warn(&AppError::CliUnlink {
            path: dest.into(),
            cause: e.to_string(),
        }),
    }
    symlink(src, dest).map_err(|e| AppError::CliLink {
        path: dest.into(),
        cause: e.to_string(),
    })
}

fn on_path(dir: &Path) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d == dir))
}
