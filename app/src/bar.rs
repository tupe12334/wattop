//! What the menu-bar item and its menu say. The Swift side draws it: app/swift/StatusBar.swift.

use serde::{Deserialize, Serialize};
use std::ffi::{CStr, CString, c_char};
use std::sync::OnceLock;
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

impl State {
    fn of(s: &Sample) -> Self {
        // The bar shows whole watts, so a drift below half a watt counts as holding.
        // Without this the warning would flicker while macOS pauses charging.
        let still = s.battery_w.round() == 0.0;
        match s.motion() {
            _ if !s.plugged_in => State::Battery,
            _ if (s.fully_charged || s.percent >= 100) && s.battery_w.round() < 0.0 => State::Weak,
            Motion::Holding if s.fully_charged || s.percent >= 100 => State::Full,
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
    note: String,
}

const NONE: &str = "—";

impl View {
    /// `last` is the latest reading, `None` before the first one.
    pub fn new(
        last: Option<&Result<Sample, String>>,
        preset: Preset,
        login: bool,
        note: &str,
    ) -> Self {
        let s = last.and_then(|r| r.as_ref().ok());
        let text = |f: &dyn Fn(&Sample) -> String| s.map_or(NONE.to_string(), f);
        let state = match last {
            Some(Ok(s)) => State::of(s),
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

/// The app and its click handler. Swift calls back through a plain C function.
static ON_CLICK: OnceLock<(AppHandle, Handler)> = OnceLock::new();

extern "C" fn clicked(id: *const c_char) {
    // SAFETY: Swift passes a C string that lives until this call returns.
    let id = unsafe { CStr::from_ptr(id) }.to_string_lossy();
    if let Some((app, handler)) = ON_CLICK.get() {
        // A panic must not unwind into Swift, which would abort the app.
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| handler(app, &id))).is_err() {
            eprintln!("wattop: menu action {id} panicked");
        }
    }
}

/// Adds the item to the menu bar. Call once, on the main thread.
/// `handler` gets the action id of each click, on the main thread.
pub fn start(app: AppHandle, handler: Handler) {
    let _ = ON_CLICK.set((app, handler));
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

/// `None` means that the menu bar keeps its last reading, so say why on stderr.
fn c_json(value: &impl Serialize) -> Option<CString> {
    let json = serde_json::to_string(value)
        .inspect_err(|e| eprintln!("wattop: cannot encode the bar JSON: {e}"))
        .ok()?;
    CString::new(json)
        .inspect_err(|e| eprintln!("wattop: cannot pass the bar JSON to Swift: {e}"))
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn charging() -> Sample {
        Sample {
            percent: 62,
            plugged_in: true,
            adapter_watts: 96,
            input_w: 58.4,
            load_w: 42.0,
            battery_w: 16.4,
            temp_c: 30.7,
            minutes_left: Some(84),
            charger_name: Some("96W USB-C Power Adapter".into()),
            power_ports: vec!["USB-C port 2".into()],
            low_power: Some(false),
            ..Default::default()
        }
    }

    fn view(s: Sample) -> View {
        View::new(Some(&Ok(s)), Preset::default(), false, "")
    }

    #[test]
    fn time_remaining_is_the_default() {
        assert_eq!(Preset::default(), Preset::TimeRemaining);
        assert_eq!(Preset::ALL[0], Preset::default());
    }

    #[test]
    fn preset_ids_match_the_settings_file() {
        for p in Preset::ALL {
            assert_eq!(
                serde_json::to_string(&p).unwrap(),
                format!("\"{}\"", p.id())
            );
            assert_eq!(Preset::from_id(p.id()), Some(p));
        }
        assert_eq!(Preset::from_id("nope"), None);
    }

    #[test]
    fn charging_counts_down_to_full() {
        let v = view(charging());
        assert_eq!(v.state, State::Charging);
        assert_eq!((v.time.as_str(), v.net.as_str()), ("1:24", "+16 W"));
        assert_eq!((v.input.as_str(), v.load.as_str()), ("58 W", "42 W"));
        assert_eq!(v.subtitle, "1 h 24 min to full");
        assert_eq!(v.columns[2][1], "+16.4 W");
    }

    #[test]
    fn unplugged_counts_down_to_empty() {
        let v = view(Sample {
            plugged_in: false,
            input_w: 0.0,
            battery_w: -12.2,
            minutes_left: Some(45),
            ..charging()
        });
        assert_eq!(v.state, State::Battery);
        assert_eq!((v.time.as_str(), v.net.as_str()), ("0:45", "−12 W"));
        assert_eq!(v.subtitle, "45 min left");
        assert_eq!(v.details[0][1], "Not Connected");
        assert_eq!(v.details[1][1], NONE);
    }

    #[test]
    fn full_battery_shows_full_and_no_flow() {
        for battery_w in [-0.3, 0.0, 0.3, 1.5] {
            let v = view(Sample {
                percent: 100,
                fully_charged: false,
                battery_w,
                minutes_left: None,
                ..charging()
            });
            assert_eq!(v.state, State::Full, "at {battery_w} W");
            assert_eq!((v.time.as_str(), v.net.as_str()), ("Full", "0 W"));
            assert_eq!(v.columns[2], ["Battery Flow".to_string(), "0.0 W".into()]);
        }
    }

    #[test]
    fn full_battery_on_weak_charger_shows_weak() {
        let v = view(Sample {
            percent: 100,
            fully_charged: false,
            battery_w: -1.5,
            minutes_left: None,
            ..charging()
        });
        assert_eq!(v.state, State::Weak);
    }

    #[test]
    fn voiceover_reads_the_detail_rows() {
        let rows = "load 42 W. Adapter 96W USB-C Power Adapter, Port USB-C port 2, Temperature 30.7 °C, Low Power Mode Off";
        let v = view(charging());
        assert!(v.spoken.ends_with(rows), "{}", v.spoken);
    }

    #[test]
    fn paused_charging_shows_the_level_and_no_warning() {
        for battery_w in [0.0, 0.4, -0.4] {
            let v = view(Sample {
                percent: 80,
                battery_w,
                minutes_left: None,
                ..charging()
            });
            assert_eq!(v.state, State::Holding);
            assert_eq!((v.time.as_str(), v.net.as_str()), ("80%", "0 W"));
        }
    }

    #[test]
    fn draining_on_a_charger_is_a_weak_charger() {
        let v = view(Sample {
            battery_w: -11.0,
            minutes_left: Some(160),
            ..charging()
        });
        assert_eq!(v.state, State::Weak);
        assert_eq!((v.time.as_str(), v.net.as_str()), ("2:40", "−11 W"));
        assert_eq!(v.subtitle, "2 h 40 min left");
    }

    #[test]
    fn missing_estimate_keeps_the_state() {
        let v = view(Sample {
            minutes_left: None,
            ..charging()
        });
        assert_eq!(v.state, State::Charging);
        assert_eq!(v.time, NONE);
        assert_eq!(v.subtitle, "Calculating time to full");
    }

    #[test]
    fn failed_sample_shows_dashes_and_the_error() {
        let failed = Err("no battery".into());
        let v = View::new(Some(&failed), Preset::default(), false, "");
        assert_eq!(v.state, State::Unknown);
        assert_eq!(v.percent, None);
        assert_eq!((v.time.as_str(), v.net.as_str()), (NONE, NONE));
        assert_eq!(v.subtitle, "no battery");
    }

    #[test]
    fn no_sample_yet_is_loading_and_not_an_error() {
        let v = View::new(None, Preset::default(), false, "");
        assert_eq!(v.state, State::Loading);
        assert_eq!((v.time.as_str(), v.net.as_str()), (NONE, NONE));
        assert_eq!(
            v.spoken,
            "Wattop: Reading Power, Waiting for the first reading"
        );
    }

    #[test]
    fn broken_watts_show_a_dash() {
        for w in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!((signed(w, 0), watts(w, 1)), (NONE.into(), NONE.into()));
        }
        assert_eq!(watts(58.44, 1), "58.4 W");
    }

    #[test]
    fn adapter_gets_its_rating_once() {
        assert_eq!(adapter(&charging()), "96W USB-C Power Adapter");
        let generic = Sample {
            charger_name: Some("pd charger".into()),
            ..charging()
        };
        assert_eq!(adapter(&generic), "pd charger (96 W)");
    }

    #[test]
    fn zero_watts_have_no_sign() {
        assert_eq!(signed(-0.3, 0), "0 W");
        assert_eq!(signed(0.04, 1), "0.0 W");
        assert_eq!(signed(-0.3, 1), "−0.3 W");
    }
}
