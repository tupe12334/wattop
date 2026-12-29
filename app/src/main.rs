//! Menu-bar app: shows live power stats in the macOS menu bar.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::os::unix::process::CommandExt;
use std::process::Command;
use std::sync::{Mutex, mpsc};
use std::time::Duration;
use tauri::{ActivationPolicy, AppHandle, Manager, RunEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use wattop::{smc, telemetry::Sample};

mod bar;
mod cli_link;
mod watchdog;
mod widget;

use bar::{Preset, View};

/// Latest sample and the menu's own state. Managed as app state behind a Mutex.
struct Shared {
    preset: Preset,
    /// `None` until the first sample arrives.
    last: Option<Result<Sample, String>>,
    /// Result of the last "Install Command-Line Tool" click.
    note: String,
    /// Whether the app starts at login. Read at start and after a login click, so a change
    /// made in System Settings shows only after a restart.
    login: bool,
    /// Why the last view choice was not saved, empty when it was.
    save_error: String,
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

fn save_preset(app: &AppHandle, preset: Preset) -> Result<(), String> {
    let msg = |m: String| {
        eprintln!("wattop: {m}");
        Err(m)
    };
    let dir = match app.path().app_config_dir() {
        Ok(dir) => dir,
        Err(e) => {
            return msg(format!(
                "cannot find the config folder to save the view: {e}"
            ));
        }
    };
    // A failed save would quietly bring back the default view at the next launch, so say why.
    if let Err(e) = std::fs::create_dir_all(&dir) {
        return msg(format!("cannot create {}: {e}", dir.display()));
    }
    let path = dir.join(PRESET_FILE);
    match serde_json::to_string(&preset) {
        Ok(json) => match std::fs::write(&path, json) {
            Ok(()) => Ok(()),
            Err(e) => msg(format!("cannot save the view to {}: {e}", path.display())),
        },
        Err(e) => msg(format!("cannot encode the view: {e}")),
    }
}

/// Changes the shared state, then shows it.
fn update(app: &AppHandle, change: impl FnOnce(&mut Shared)) {
    let state = app.state::<Mutex<Shared>>();
    let mut g = state.lock().unwrap_or_else(|e| e.into_inner());
    change(&mut g);
    // Send it under the lock, so that two threads cannot show their readings out of order.
    // This cannot deadlock only because `wattop_bar_update` hands the drawing to the main thread
    // and returns. If it ever calls back into `on_menu` before it returns, unlock first.
    let shown = format!("{} {}", g.save_error, g.note).trim().to_owned();
    bar::show(&View::new(g.last.as_ref(), g.preset, g.login, &shown));
}

/// Runs the bundled TUI in iTerm2 when present, else `wattop` from PATH in Terminal.
fn open_dashboard() {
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
    // Reap the child on a thread, so that it does not stay defunct.
    if let Ok(mut child) = spawned {
        std::thread::spawn(move || {
            let _ = child.wait();
        });
    }
}

/// Starts a new copy of the app, then the caller exits. Keeps the old process if the start fails.
fn restart_app() {
    eprintln!("wattop: the sampler loop stalled for 60 s, restarting");
    let started = std::env::current_exe().and_then(|exe| {
        // A new process group keeps launchd from killing the new copy with the old job.
        Command::new(exe).process_group(0).spawn()
    });
    match started {
        Ok(_) => std::process::exit(1),
        Err(e) => eprintln!("wattop: cannot restart the app, keeping the old process: {e}"),
    }
}

fn on_menu(app: &AppHandle, id: &str) {
    if let Some(preset) = id.strip_prefix("preset:").and_then(Preset::from_id) {
        let r = save_preset(app, preset);
        update(app, |s| {
            s.preset = preset;
            s.save_error = r.err().unwrap_or_default();
        });
        return;
    }
    match id {
        "login" => {
            let al = app.autolaunch();
            let changed = al
                .is_enabled()
                .and_then(|on| if on { al.disable() } else { al.enable() });
            let on = al.is_enabled();
            update(app, |s| {
                match on {
                    Ok(v) => s.login = v,
                    Err(e) => s.save_error = format!("cannot read Launch at Login: {e}"),
                }
                if let Err(e) = changed {
                    s.save_error = format!("cannot change Launch at Login: {e}");
                }
            });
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

/// Shows a menu action that panicked, so the user sees that it failed.
fn show_menu_panic(app: &AppHandle, msg: String) {
    update(app, |s| s.save_error = msg);
}

fn setup(app: &mut tauri::App) {
    app.set_activation_policy(ActivationPolicy::Accessory);
    let handle = app.handle().clone();
    let login = handle.autolaunch().is_enabled();
    app.manage(Mutex::new(Shared {
        preset: load_preset(&handle),
        last: None,
        note: String::new(),
        login: login.as_ref().copied().unwrap_or(false),
        save_error: login
            .err()
            .map(|e| format!("cannot read Launch at Login: {e}"))
            .unwrap_or_default(),
    }));
    bar::start(handle.clone(), on_menu, show_menu_panic);
    update(&handle, |_| ());

    // Same sampling as the TUI: the SMC is opened once and read every tick.
    let smc = smc::Smc::open().ok();
    let (tick_tx, tick_rx) = mpsc::channel();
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
