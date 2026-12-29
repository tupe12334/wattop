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
    view_after(0, s)
}

fn view_after(drain: u32, s: Sample) -> View {
    View::new(Some(&Ok(s)), drain, Preset::default(), false, "", "")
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
    for battery_w in [-20.0, -0.3, 0.0, 0.3, 1.5] {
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
fn full_battery_shows_weak_only_after_a_steady_drain() {
    for (percent, fully_charged) in [(100, false), (99, true)] {
        let full = |battery_w| Sample {
            percent,
            fully_charged,
            battery_w,
            minutes_left: None,
            ..charging()
        };
        let mut run = 0;
        for _ in 1..STEADY_DRAIN {
            run = full_drain(run, &full(-1.5));
        }
        let v = view_after(run, full(-1.5));
        assert_eq!(v.state, State::Full);
        assert_eq!((v.time.as_str(), v.net.as_str()), ("Full", "0 W"));
        assert_eq!(full_drain(run, &full(0.4)), 0);
        run = full_drain(run, &full(-1.5));
        let v = view_after(run, full(-1.5));
        assert_eq!(v.state, State::Weak);
        assert_eq!((v.time.as_str(), v.net.as_str()), (NONE, "−2 W"));
    }
}

#[test]
fn a_panic_in_a_menu_action_is_caught() {
    assert!(catch_panic("login", || ()).is_none());
    let err = catch_panic("login", || panic!("boom")).unwrap();
    assert!(
        matches!(err, AppError::MenuPanic { action, cause } if action == "login" && cause == "boom")
    );
}

#[test]
fn voiceover_reads_the_error_and_the_note() {
    let v = View::new(
        Some(&Ok(charging())),
        0,
        Preset::default(),
        false,
        "Cannot save the view\n[SAVE_PRESET]",
        "Log: wattop.log",
    );
    assert!(
        v.spoken
            .ends_with("Cannot save the view [SAVE_PRESET] Log: wattop.log"),
        "{}",
        v.spoken
    );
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
fn failed_sample_shows_dashes_and_the_short_message() {
    let failed = Err(AppError::Sample {
        cause: "no battery".into(),
    }
    .to_string());
    let v = View::new(Some(&failed), 0, Preset::default(), false, "", "");
    assert_eq!(v.state, State::Unknown);
    assert_eq!(v.percent, None);
    assert_eq!((v.time.as_str(), v.net.as_str()), (NONE, NONE));
    assert_eq!(v.subtitle, "cannot read the power");
    assert!(!v.spoken.contains("no battery"), "{}", v.spoken);
}

#[test]
fn no_sample_yet_is_loading_and_not_an_error() {
    let v = View::new(None, 0, Preset::default(), false, "", "");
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

#[test]
fn panic_text_reads_only_text_payloads() {
    assert_eq!(panic_text(&"boom"), "boom");
    assert_eq!(panic_text(&String::from("boom")), "boom");
    assert_eq!(panic_text(&42_u32), "unknown panic");
    assert_eq!(panic_text(&String::new()), "unknown panic");
}
