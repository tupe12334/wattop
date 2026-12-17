//! Menu-bar app: shows live power stats in the macOS menu bar.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::process::Command;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{ActivationPolicy, AppHandle, Manager, RunEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use wattop::{smc, telemetry::Sample};

mod bar;
mod cli_link;
mod widget;

use bar::{Preset, View};

/// Latest sample and the menu's own state. Managed as app state behind a Mutex.
struct Shared {
    preset: Preset,
    /// `None` until the first sample arrives.
    last: Option<Result<Sample, String>>,
    /// Result of the last "Install Command-Line Tool" click.
    note: String,
}

/// Holds one `Preset::id` as a JSON string, in the app config directory. On macOS that is
/// ~/Library/Application Support/<identifier in tauri.conf.json>. A missing or invalid file
/// means the default view. Versions up to 0.5.0 used selection.json, which is no longer read.
const PRESET_FILE: &str = "preset.json";

fn load_preset(app: &AppHandle) -> Preset {
    app.path()
        .app_config_dir()
        .ok()
        .and_then(|d| std::fs::read_to_string(d.join(PRESET_FILE)).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn save_preset(app: &AppHandle, preset: Preset) {
    let Ok(dir) = app.path().app_config_dir() else {
        return;
    };
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(json) = serde_json::to_string(&preset) {
        let _ = std::fs::write(dir.join(PRESET_FILE), json);
    }
}

/// Changes the shared state, then shows it.
fn update(app: &AppHandle, change: impl FnOnce(&mut Shared)) {
    let login = app.autolaunch().is_enabled().unwrap_or(false);
    let state = app.state::<Mutex<Shared>>();
    let mut g = state.lock().unwrap_or_else(|e| e.into_inner());
    change(&mut g);
    // Send it under the lock, so that two threads cannot show their readings out of order.
    // This cannot deadlock only because `wattop_bar_update` hands the drawing to the main thread
    // and returns. If it ever calls back into `on_menu` before it returns, unlock first.
    bar::show(&View::new(g.last.as_ref(), g.preset, login, &g.note));
}

/// Runs the bundled TUI in iTerm2 when present, else `wattop` from PATH in Terminal.
fn open_dashboard() {
    let _ = match cli_link::bundled_cli() {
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
}

fn on_menu(app: &AppHandle, id: &str) {
    if let Some(preset) = id.strip_prefix("preset:").and_then(Preset::from_id) {
        save_preset(app, preset);
        update(app, |s| s.preset = preset);
        return;
    }
    match id {
        "login" => {
            let al = app.autolaunch();
            let _ = if al.is_enabled().unwrap_or(false) {
                al.disable()
            } else {
                al.enable()
            };
            update(app, |_| ());
        }
        "open" => open_dashboard(),
        "install_cli" => {
            let note = cli_link::install();
            update(app, |s| s.note = note);
        }
        "quit" => app.exit(0),
        _ => {}
    }
}

fn setup(app: &mut tauri::App) {
    app.set_activation_policy(ActivationPolicy::Accessory);
    let handle = app.handle().clone();
    app.manage(Mutex::new(Shared {
        preset: load_preset(&handle),
        last: None,
        note: String::new(),
    }));
    bar::start(handle.clone(), on_menu);
    update(&handle, |_| ());

    // Same sampling as the TUI: the SMC is opened once and read every tick.
    let smc = smc::Smc::open().ok();
    std::thread::spawn(move || {
        let mut widget = widget::Reloader::default();
        loop {
            let r = wattop::sample(smc.as_ref()).map_err(|e| format!("{e:#}"));
            let port = r
                .as_ref()
                .ok()
                .map(|s| (s.plugged_in, !s.port_out.is_empty()));
            update(&handle, |s| s.last = Some(r));
            widget.tick(port);
            std::thread::sleep(Duration::from_secs(1));
        }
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
