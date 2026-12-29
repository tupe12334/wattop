//! What the menu-bar item and its menu say. The Swift side draws it: app/swift/StatusBar.swift.

use crate::error::AppError;
use crate::log;
use serde::{Deserialize, Serialize};
use std::ffi::{CStr, CString, c_char};
use std::sync::OnceLock;
use std::time::Duration;
use tauri::AppHandle;
use wattop::telemetry::{Motion, Sample};

/// What the menu-bar item shows.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum Preset {
    /// Time until the battery is full or empty.
    #[default]
    TimeRemaining,
    /// Charge as a gauge, and the battery's net watts.
    BatteryFlow,
    /// Charger watts in, and the watts the Mac uses.
    InputLoad,
}

impl Preset {
    /// Menu order.
    pub const ALL: [Preset; 3] = [
        Preset::TimeRemaining,
        Preset::BatteryFlow,
        Preset::InputLoad,
    ];

    /// The name in the settings file (`PRESET_FILE` in main.rs), the menu action and the Swift
    /// code. A changed name resets the choice of everyone who saved the old one.
    pub fn id(self) -> &'static str {
        match self {
            Preset::TimeRemaining => "time_remaining",
            Preset::BatteryFlow => "battery_flow",
            Preset::InputLoad => "input_load",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.id() == id)
    }

    fn label(self) -> &'static str {
        match self {
            Preset::TimeRemaining => "Time Remaining",
            Preset::BatteryFlow => "Battery Flow",
            Preset::InputLoad => "Input and Load",
        }
    }
}

/// Which symbol and words the reading gets. `time()` picks the Time Remaining text,
/// `symbolName()` in app/swift/StatusBar.swift the symbol next to it, and `gauge()` there
/// the mark inside the gauge.
#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
enum State {
    /// Plug, `Full`.
    Full,
    /// On a charger, and the battery neither gains nor loses. Plug, the charge.
    Holding,
    /// Bolt, time to full.
    Charging,
    /// Hourglass, time left.
    Battery,
    /// On a charger, but the battery drains: the load is above what the charger gives.
    /// Bolt with a warning, time left. The gauge has a `!`.
    Weak,
    /// The app has just started and has no sample yet. Three dots, and an empty gauge.
    Loading,
    /// Sampling failed. Question mark, also in the gauge.
    Unknown,
}

/// The sampler takes one reading per interval. `main.rs` sleeps for it between readings.
pub const SAMPLE_INTERVAL: Duration = Duration::from_secs(1);

/// How long a full battery must drain on a charger before the charger counts as too weak.
/// The battery covers short load peaks on a good charger too. Without the SMC, macOS repeats one
/// peak for about 20 samples.
const STEADY_DRAIN_TIME: Duration = Duration::from_secs(60);

/// `STEADY_DRAIN_TIME` in samples, for `full_drain`.
const STEADY_DRAIN: u32 = (STEADY_DRAIN_TIME.as_secs() / SAMPLE_INTERVAL.as_secs()) as u32;

fn is_full(s: &Sample) -> bool {
    s.fully_charged || s.percent >= 100
}

/// Counts the samples in a row in which a full battery drains on a charger. `run` is the count
/// before `s`.
pub fn full_drain(run: u32, s: &Sample) -> u32 {
    if s.plugged_in && is_full(s) && s.battery_w.round() < 0.0 {
        run.saturating_add(1)
    } else {
        0
    }
}

impl State {
    fn of(s: &Sample, full_drain: u32) -> Self {
        // The bar shows whole watts, so a drift below half a watt counts as holding.
        // Without this the warning would flicker while macOS pauses charging.
        let still = s.battery_w.round() == 0.0;
        match s.motion() {
            _ if !s.plugged_in => State::Battery,
            Motion::Holding if full_drain >= STEADY_DRAIN => State::Weak,
            Motion::Holding if is_full(s) => State::Full,
            Motion::Holding => State::Holding,
            _ if still => State::Holding,
            Motion::Charging => State::Charging,
            Motion::Draining => State::Weak,
        }
    }

    fn title(self) -> &'static str {
        match self {
            State::Full => "Fully Charged",
            State::Holding => "Not Charging",
            State::Charging => "Charging",
            State::Battery => "On Battery",
            State::Weak => "Charger Too Weak",
            State::Loading => "Reading Power",
            State::Unknown => "No Power Data",
        }
    }
}

/// Everything the Swift side shows. Mirrors `BarView` in app/swift/StatusBar.swift.
#[derive(Serialize, PartialEq, Debug)]
pub struct View {
    preset: Preset,
    state: State,
    percent: Option<i64>,
    time: String,
    net: String,
    input: String,
    load: String,
    title: String,
    subtitle: String,
    charge: String,
    columns: [[String; 2]; 3],
    details: [[String; 2]; 4],
    spoken: String,
    login: bool,
    error: String,
    note: String,
}

const NONE: &str = "—";

impl View {
    /// `last` is the latest reading, `None` before the first one. `drain` is its `full_drain`.
    pub fn new(
        last: Option<&Result<Sample, String>>,
        drain: u32,
        preset: Preset,
        login: bool,
        error: &str,
        note: &str,
    ) -> Self {
        let s = last.and_then(|r| r.as_ref().ok());
        let text = |f: &dyn Fn(&Sample) -> String| s.map_or(NONE.to_string(), f);
        let state = match last {
            Some(Ok(s)) => State::of(s, drain),
            Some(Err(_)) => State::Unknown,
            None => State::Loading,
        };
        // A full battery trades a few watts with the charger all the time. That is not a flow.
        let net_w = |s: &Sample| match state {
            State::Full | State::Holding => 0.0,
            _ => s.battery_w,
        };
        let net = text(&|s| signed(net_w(s), 0));
        let input = text(&|s| watts(s.input_w, 0));
        let load = text(&|s| watts(s.load_w, 0));
        let charge = text(&|s| format!("{}%", s.percent));
        let subtitle = match last {
            Some(Ok(s)) => subtitle(s, state),
            Some(Err(e)) => e.clone(),
            None => "Waiting for the first reading".into(),
        };
        let title = state.title();
        let row = |label: &str, value: String| [label.to_string(), value];
        // The Summary item in docs/menu-bar-app.md names these rows.
        let details = [
            row("Adapter", text(&adapter)),
            row("Port", text(&port)),
            row("Temperature", text(&|s| format!("{:.1} °C", s.temp_c))),
            row(
                "Low Power Mode",
                text(&|s| match s.low_power {
                    Some(true) => "On".into(),
                    Some(false) => "Off".into(),
                    None => NONE.into(),
                }),
            ),
        ];
        // VoiceOver reads the summary as one element, so it says the detail rows too.
        let rows = details.clone().map(|[l, v]| format!("{l} {v}")).join(", ");
        let spoken = match s {
            Some(_) => format!(
                "Wattop: {title}, {charge}, {subtitle}. Battery {net}, input {input}, load {load}. {rows}"
            ),
            None => format!("Wattop: {title}, {subtitle}"),
        };
        // The error and the note are not in the summary above. A newline would split the speech.
        let spoken = [spoken.as_str(), error, note]
            .into_iter()
            .filter(|t| !t.is_empty())
            .map(|t| t.replace('\n', " "))
            .collect::<Vec<_>>()
            .join(" ");
        Self {
            preset,
            state,
            percent: s.map(|s| s.percent),
            time: text(&|s| time(s, state)),
            title: title.into(),
            columns: [
                row("Input", text(&|s| watts(s.input_w, 1))),
                row("Load", text(&|s| watts(s.load_w, 1))),
                row("Battery Flow", text(&|s| signed(net_w(s), 1))),
            ],
            details,
            net,
            input,
            load,
            subtitle,
            charge,
            spoken,
            login,
            error: error.into(),
            note: note.into(),
        }
    }
}

/// Watts without a plus sign. A broken sensor value that is not a number becomes a dash.
fn watts(w: f64, decimals: usize) -> String {
    if w.is_finite() {
        format!("{w:.decimals$} W")
    } else {
        NONE.into()
    }
}

/// Watts with a sign. A value that rounds to zero has none.
fn signed(w: f64, decimals: usize) -> String {
    if !w.is_finite() {
        return NONE.into();
    }
    let abs = format!("{:.decimals$}", w.abs());
    let sign = match abs.parse::<f64>() {
        Ok(0.0) => "",
        _ if w < 0.0 => "−",
        _ => "+",
    };
    format!("{sign}{abs} W")
}

/// The short text of the Time Remaining preset.
fn time(s: &Sample, state: State) -> String {
    match (state, s.minutes_left) {
        (State::Full, _) => "Full".into(),
        // Nothing to count down to, so say where the battery rests.
        (State::Holding, _) => format!("{}%", s.percent),
        // The width holds five characters.
        (_, Some(m)) => {
            let m = m.min(99 * 60 + 59);
            format!("{}:{:02}", m / 60, m % 60)
        }
        (_, None) => NONE.into(),
    }
}

/// The line below the menu's title.
fn subtitle(s: &Sample, state: State) -> String {
    let goal = match state {
        State::Full | State::Holding => return "Running on the charger".into(),
        State::Charging => "to full",
        _ => "left",
    };
    match s.minutes_left {
        Some(m) if m < 60 => format!("{m} min {goal}"),
        Some(m) => format!("{} h {:02} min {goal}", m / 60, m % 60),
        None => format!("Calculating time {goal}"),
    }
}

/// The charger's name, with its rating when the name does not give it.
fn adapter(s: &Sample) -> String {
    if !s.plugged_in {
        return "Not Connected".into();
    }
    let name = s.charger_name.as_deref().unwrap_or("Charger");
    let watts = s.adapter_watts;
    let rated = [format!("{watts}W"), format!("{watts} W")]
        .iter()
        .any(|r| name.contains(r));
    if rated || watts == 0 {
        name.into()
    } else {
        format!("{name} ({watts} W)")
    }
}

fn port(s: &Sample) -> String {
    if s.plugged_in && !s.power_ports.is_empty() {
        s.power_ports.join(", ")
    } else {
        NONE.into()
    }
}

unsafe extern "C" {
    fn wattop_bar_start(presets: *const c_char, action: extern "C" fn(*const c_char));
    fn wattop_bar_update(view: *const c_char);
}

type Handler = fn(&AppHandle, &str);
/// Gets the error of a menu action that panicked, to show the user.
type OnPanic = fn(&AppHandle, AppError);

/// The app, its click handler and its panic handler. Swift calls back through a plain C function.
static ON_CLICK: OnceLock<(AppHandle, Handler, OnPanic)> = OnceLock::new();

extern "C" fn clicked(id: *const c_char) {
    // SAFETY: Swift passes a C string that lives until this call returns.
    let id = unsafe { CStr::from_ptr(id) }.to_string_lossy();
    if let Some((app, handler, on_panic)) = ON_CLICK.get()
        && let Some(err) = catch_panic(&id, || handler(app, &id))
    {
        // Showing the error can panic for the same reason. The log then has both.
        catch_panic(&id, || on_panic(app, err));
    }
}

/// Runs `f` and logs a panic in it. A panic must not unwind into Swift, which would abort the app.
fn catch_panic(action: &str, f: impl FnOnce()) -> Option<AppError> {
    let p = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).err()?;
    let err = AppError::MenuPanic {
        action: action.to_string(),
        cause: panic_text(&*p),
    };
    log::error(&err);
    Some(err)
}

/// The text of a panic payload. A payload that is not text, or is empty, gives `unknown panic`.
fn panic_text(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown panic".to_string())
}

/// Adds the item to the menu bar. Call once, on the main thread.
/// `handler` gets the action id of each click, on the main thread.
/// `on_panic` gets the error of a click whose handler panicked.
pub fn start(app: AppHandle, handler: Handler, on_panic: OnPanic) {
    let _ = ON_CLICK.set((app, handler, on_panic));
    if let Some(list) = c_json(&Preset::ALL.map(|p| [p.id(), p.label()])) {
        // SAFETY: Swift copies the string before it returns. `clicked` is a static function.
        unsafe { wattop_bar_start(list.as_ptr(), clicked) };
    }
}

/// Shows a reading. Any thread can call it: Swift moves the work to the main thread.
pub fn show(view: &View) {
    if let Some(json) = c_json(view) {
        // SAFETY: Swift copies the string before it returns.
        unsafe { wattop_bar_update(json.as_ptr()) };
    }
}

/// `None` means that the menu bar keeps its last reading, so log why.
fn c_json(value: &impl Serialize) -> Option<CString> {
    let json = serde_json::to_string(value)
        .inspect_err(|e| {
            log::error(&AppError::BarJson {
                cause: e.to_string(),
            })
        })
        .ok()?;
    CString::new(json)
        .inspect_err(|e| {
            log::error(&AppError::BarText {
                cause: e.to_string(),
            })
        })
        .ok()
}

#[cfg(test)]
mod tests;
