//! Menu-bar app: shows live power stats in the macOS menu bar.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::io::ErrorKind;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command};
use std::sync::{Mutex, MutexGuard, mpsc};
use std::time::Duration;
use tauri::{ActivationPolicy, AppHandle, Manager, RunEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use wattop::{smc, telemetry::Sample};

mod bar;
mod cli_link;
mod error;
mod log;
mod watchdog;
mod widget;

use bar::{Preset, View};
use error::AppError;

/// Latest sample and the menu's own state. Managed as app state behind a Mutex.
struct Shared {
    preset: Preset,
    /// `None` until the first sample arrives. An `Err` holds the short message for the menu.
    last: Option<Result<Sample, String>>,
    /// `bar::full_drain` up to `last`.
    full_drain: u32,
    /// Result of the last "Install Command-Line Tool" click.
    note: String,
    /// Why the last menu action failed.
    action_error: Option<AppError>,
    /// Counts the menu actions. A late failure compares it to see if a newer action came after it.
    actions: u64,
}

/// Holds one `Preset::id` as a JSON string, in the app config directory. On macOS that is
/// ~/Library/Application Support/<identifier in tauri.conf.json>. A missing file means the
/// default view, and logs nothing. An invalid file logs and means the default view too.
/// Versions up to 0.5.0 used selection.json, which is no longer read.
const PRESET_FILE: &str = "preset.json";

/// The log file, in the app config directory, next to the preset.
const LOG_FILE: &str = "wattop.log";

/// The last login-item check that failed. A repeat stays quiet until a check succeeds.
static LOGIN_CHECK: Mutex<Option<String>> = Mutex::new(None);

fn load_preset(app: &AppHandle) -> Preset {
    let dir = match app.path().app_config_dir() {
        Ok(dir) => dir,
        Err(e) => {
            log::error(&AppError::ConfigDir {
                cause: e.to_string(),
            });
            return Preset::default();
        }
    };
    let path = dir.join(PRESET_FILE);
    match std::fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_else(|e| {
            log::error(&AppError::ParsePreset {
                path,
                cause: e.to_string(),
            });
            Preset::default()
        }),
        Err(e) if e.kind() == ErrorKind::NotFound => Preset::default(),
        Err(e) => {
            log::error(&AppError::ReadPreset {
                path,
                cause: e.to_string(),
            });
            Preset::default()
        }
    }
}

fn save_preset(app: &AppHandle, preset: Preset) -> Result<(), AppError> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| AppError::ConfigDir {
            cause: e.to_string(),
        })?;
    std::fs::create_dir_all(&dir).map_err(|e| AppError::CreateDir {
        path: dir.clone(),
        cause: e.to_string(),
    })?;
    let json = serde_json::to_string(&preset).map_err(|e| AppError::EncodePreset {
        cause: e.to_string(),
    })?;
    let path = dir.join(PRESET_FILE);
    std::fs::write(&path, json).map_err(|e| AppError::SavePreset {
        path,
        cause: e.to_string(),
    })
}

/// Whether launch at login is on. A failed check logs once until it works.
fn login_on(app: &AppHandle) -> Result<bool, AppError> {
    let mut seen = LOGIN_CHECK.lock().unwrap_or_else(|e| e.into_inner());
    match app.autolaunch().is_enabled() {
        Ok(on) => {
            *seen = None;
            Ok(on)
        }
        Err(e) => {
            let err = AppError::LoginRead {
                cause: e.to_string(),
            };
            log::error_once(&mut seen, &err);
            Err(err)
        }
    }
}

fn shared(app: &AppHandle) -> MutexGuard<'_, Shared> {
    app.state::<Mutex<Shared>>()
        .inner()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// Changes the shared state, then shows it.
fn update(app: &AppHandle, change: impl FnOnce(&mut Shared)) {
    // The menu shows a failed check until a check works, with the item off.
    let (login, login_error) = match login_on(app) {
        Ok(on) => (on, None),
        Err(e) => (false, Some(e)),
    };
    let mut g = shared(app);
    change(&mut g);
    // Send it under the lock, so that two threads cannot show their readings out of order.
    // This cannot deadlock only because `wattop_bar_update` hands the drawing to the main thread
    // and returns. If it ever calls back into `on_menu` before it returns, unlock first.
    let errors: Vec<&AppError> = login_error.iter().chain(&g.action_error).collect();
    bar::show(&View::new(
        g.last.as_ref(),
        g.full_drain,
        g.preset,
        login,
        &error::menu_text(&errors),
        &g.note,
    ));
}

/// Runs the bundled TUI in iTerm2 when present, else `wattop` from PATH in Terminal.
fn open_dashboard(app: &AppHandle) -> Result<(), AppError> {
    let spawned = match cli_link::bundled_cli() {
        Some(p) => {
            let cmd = p
                .display()
                .to_string()
                .replace('\\', "\\\\")
                .replace('"', "\\\"");
            Command::new("osascript")
                .args(["-e", &format!(r#"tell application "iTerm2" to create window with default profile command "{cmd}""#)])
                .spawn()
        }
        None => Command::new("osascript")
            .args(["-e", r#"tell application "Terminal" to do script "wattop""#])
            .spawn(),
    };
    let child = spawned.map_err(|e| AppError::OpenDashboard {
        cause: e.to_string(),
    })?;
    wait_for_script(app.clone(), child);
    Ok(())
}

/// Reports a failed `osascript` run. It waits on its own thread, so the menu keeps working.
/// A failure after a newer menu action goes only to the log.
fn wait_for_script(app: AppHandle, mut child: Child) {
    let action = shared(&app).actions;
    std::thread::spawn(move || {
        let cause = match child.wait() {
            Ok(status) if status.success() => return,
            Ok(status) => status.to_string(),
            Err(e) => e.to_string(),
        };
        let e = AppError::DashboardExit { cause };
        log::error(&e);
        update(&app, |s| {
            if s.actions == action {
                s.action_error = Some(e);
            }
        });
    });
}

/// Starts a new copy of the app, then the caller exits. Keeps the old process if the start fails.
fn restart_app() {
    log::error(&AppError::SamplerStall);
    let started = std::env::current_exe().and_then(|exe| {
        // A new process group keeps launchd from killing the new copy with the old job.
        Command::new(exe).process_group(0).spawn()
    });
    match started {
        Ok(_) => std::process::exit(1),
        Err(e) => log::error(&AppError::Restart {
            cause: e.to_string(),
        }),
    }
}

fn on_menu(app: &AppHandle, id: &str) {
    // A new action clears the last failure. A failing action sets it again.
    {
        let mut g = shared(app);
        g.action_error = None;
        g.actions += 1;
    }
    match run_action(app, id) {
        Ok(()) => update(app, |_| ()),
        Err(e) => fail(app, e),
    }
}

fn run_action(app: &AppHandle, id: &str) -> Result<(), AppError> {
    if let Some(preset) = id.strip_prefix("preset:").and_then(Preset::from_id) {
        // The view changes even when the save fails. The menu then says that it is not saved.
        shared(app).preset = preset;
        return save_preset(app, preset);
    }
    match id {
        "login" => {
            let al = app.autolaunch();
            let enable = !matches!(login_on(app), Ok(true));
            let result = if enable { al.enable() } else { al.disable() };
            return result.map_err(|e| AppError::LoginSet {
                enable,
                cause: e.to_string(),
            });
        }
        "open" => return open_dashboard(app),
        "install_cli" => {
            let note = cli_link::install();
            shared(app).note = note;
        }
        "quit" => app.exit(0),
        _ => {}
    }
    Ok(())
}

/// Logs a failed menu action and shows it in the menu.
fn fail(app: &AppHandle, e: AppError) {
    log::error(&e);
    show_error(app, e);
}

fn show_error(app: &AppHandle, e: AppError) {
    update(app, |s| s.action_error = Some(e));
}

fn setup(app: &mut tauri::App) {
    app.set_activation_policy(ActivationPolicy::Accessory);
    let handle = app.handle().clone();
    if let Ok(dir) = handle.path().app_config_dir() {
        log::set_file(dir.join(LOG_FILE));
    }
    app.manage(Mutex::new(Shared {
        preset: load_preset(&handle),
        last: None,
        full_drain: 0,
        note: String::new(),
        action_error: None,
        actions: 0,
    }));
    bar::start(handle.clone(), on_menu, show_error);
    update(&handle, |_| ());

    // Same sampling as the TUI: the SMC is opened once and read every tick.
    let smc = match smc::Smc::open() {
        Ok(smc) => Some(smc),
        Err(e) => {
            // The sampler still runs, on the IORegistry watts.
            log::warn(&AppError::SmcOpen {
                cause: format!("{e:#}"),
            });
            None
        }
    };
    let (tick_tx, tick_rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut widget = widget::Reloader::default();
        // The last sample failure logged. A repeat stays quiet until a sample succeeds.
        let mut seen = None;
        loop {
            let r = match wattop::sample(smc.as_ref()) {
                Ok(s) => {
                    seen = None;
                    Ok(s)
                }
                Err(e) => {
                    let err = AppError::Sample {
                        cause: format!("{e:#}"),
                    };
                    log::error_once(&mut seen, &err);
                    Err(err.to_string())
                }
            };
            let port = r
                .as_ref()
                .ok()
                .map(|s| (s.plugged_in, !s.port_out.is_empty()));
            update(&handle, |s| {
                s.full_drain = r.as_ref().map_or(0, |r| bar::full_drain(s.full_drain, r));
                s.last = Some(r);
            });
            widget.tick(port);
            // Fails once the watchdog has returned. The loop must keep running anyway.
            let _ = tick_tx.send(());
            std::thread::sleep(Duration::from_secs(1));
        }
    });
    std::thread::spawn(move || {
        watchdog::watch(tick_rx, Duration::from_secs(60), restart_app);
    });
}

fn main() -> tauri::Result<()> {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .setup(|app| {
            setup(app);
            Ok(())
        })
        .build(tauri::generate_context!())?;
    app.run(|_, event| {
        // Menu bar only: keep running when no window exists.
        if let RunEvent::ExitRequested {
            api, code: None, ..
        } = event
        {
            api.prevent_exit();
        }
    });
    Ok(())
}
