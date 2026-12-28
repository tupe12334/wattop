//! Reloads the desktop widget, only while the user can see a desktop widget.
//! WidgetKit has no "now visible" event for a widget, so the app watches the window list.
//! The Swift side is in app/swift/WidgetBridge.swift.

use std::ffi::{CStr, CString, c_char};
use std::fmt;
use std::time::{Duration, Instant};

/// Time between reloads while a widget stays on screen.
// ponytail: the widget reads the IORegistry watts, which change about every 20 s.
// A shorter interval reloads the same numbers. macOS grants this pace while a widget is visible.
const INTERVAL: Duration = Duration::from_secs(20);

unsafe extern "C" {
    fn wattop_widget_reload();
    fn wattop_widgets_on_screen(visible: *mut bool) -> bool;
    fn wattop_log_error(code: *const c_char, message: *const c_char);
}

/// macOS gave no window list, so the app cannot tell if a desktop widget shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct WindowListUnreadable;

impl WindowListUnreadable {
    /// A fixed code to search for in the macOS log.
    const CODE: &CStr = c"widget-window-list";
}

impl fmt::Display for WindowListUnreadable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(
            "cannot read the macOS window list, so the desktop widget waits to reload. The app tries again on the next sample",
        )
    }
}

/// True when the user can see a desktop widget.
fn widget_visible() -> Result<bool, WindowListUnreadable> {
    let mut visible = false;
    // SAFETY: `visible` is a valid bool for the whole call, and Swift does not keep the pointer.
    // The function is thread-safe.
    if unsafe { wattop_widgets_on_screen(&mut visible) } {
        Ok(visible)
    } else {
        Err(WindowListUnreadable)
    }
}

/// Writes the error to the macOS log, because nobody sees the stderr of an app that Finder started.
fn log_error(err: WindowListUnreadable) {
    let message = CString::new(err.to_string()).unwrap_or_default();
    // SAFETY: both strings end in NUL and live for the whole call. The function is thread-safe.
    unsafe { wattop_log_error(WindowListUnreadable::CODE.as_ptr(), message.as_ptr()) };
}

/// Samples in a row that must see a widget before the first reload. A swipe between
/// Spaces shows the desktop for a moment, and that is not the user looking at it.
const SETTLE: u32 = 2;

/// Samples between window-list scans while no widget is on screen.
const HIDDEN_SCAN_EVERY: u32 = 3;

/// Decides when to reload. Call `tick` once per sample.
#[derive(Default)]
pub struct Reloader {
    last: Option<Instant>,
    /// Samples in a row that saw a desktop widget.
    seen: u32,
    /// Samples left before the next scan of the window list.
    skip: u32,
    /// What the port did at the last sample.
    port: Option<Port>,
    /// Why the last scan failed, or None when it worked.
    error: Option<WindowListUnreadable>,
}

/// What the power port does: a charger is plugged in, and a port powers a device.
/// A change of either turns a station or a leg of the widget on or off.
pub type Port = (bool, bool);

impl Reloader {
    /// `port` is None when the sample failed.
    pub fn tick(&mut self, port: Option<Port>) {
        if self.skip > 0 {
            // Hidden at the last scan. A hidden widget never reloads, so nothing is due.
            self.skip -= 1;
            if port.is_some() {
                self.port = port;
            }
            return;
        }
        let visible = widget_visible();
        if let Some(err) = new_error(self.error, visible.err()) {
            log_error(err);
        }
        self.error = visible.err();
        (self.seen, self.skip) = after_scan(self.seen, visible);
        let changed = port.is_some() && self.port.is_some() && port != self.port;
        if port.is_some() {
            self.port = port;
        }
        if due(self.seen, self.last.map(|t| t.elapsed()), changed) {
            // SAFETY: the function takes no arguments and is thread-safe.
            unsafe { wattop_widget_reload() };
            self.last = Some(Instant::now());
        }
    }
}

/// The error to print: only when it starts, so that a failure that stays
/// does not print on every sample.
fn new_error(
    last: Option<WindowListUnreadable>,
    now: Option<WindowListUnreadable>,
) -> Option<WindowListUnreadable> {
    now.filter(|_| now != last)
}

/// The new `seen` and `skip` counts after a scan. Scans run on every sample while a
/// widget shows, and less often while none does. An unreadable window list clears both
/// counts, so the next sample scans again.
fn after_scan(seen: u32, visible: Result<bool, WindowListUnreadable>) -> (u32, u32) {
    match visible {
        Ok(true) => (seen.saturating_add(1), 0),
        Ok(false) => (0, HIDDEN_SCAN_EVERY - 1),
        Err(_) => (0, 0),
    }
}

/// Reload when a widget has settled on screen, then every `INTERVAL` while it stays there.
/// Reload at once when the port changes, so that a plug or an unplug shows without a wait.
/// Never reload a hidden widget: it reloads when it comes back.
fn due(seen: u32, since_last: Option<Duration>, port_changed: bool) -> bool {
    seen == SETTLE || (seen > SETTLE && (port_changed || since_last.is_none_or(|d| d >= INTERVAL)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_widget_never_reloads() {
        assert!(!due(0, None, false));
        assert!(!due(0, Some(Duration::from_secs(3600)), true));
    }

    #[test]
    fn hidden_widget_backs_off_and_visible_widget_scans_every_sample() {
        assert_eq!(after_scan(5, Ok(false)), (0, HIDDEN_SCAN_EVERY - 1));
        assert_eq!(after_scan(0, Ok(true)), (1, 0));
        assert_eq!(after_scan(u32::MAX, Ok(true)), (u32::MAX, 0));
    }

    #[test]
    fn unreadable_window_list_scans_again_on_the_next_sample() {
        let unreadable = Err(WindowListUnreadable);
        assert_eq!(after_scan(5, unreadable), (0, 0));
        assert_eq!(after_scan(0, unreadable), (0, 0));
    }

    #[test]
    fn scan_error_prints_when_it_starts_and_not_on_each_sample() {
        let unreadable = Some(WindowListUnreadable);
        assert_eq!(new_error(None, unreadable), unreadable);
        assert_eq!(new_error(unreadable, unreadable), None);
        assert_eq!(new_error(unreadable, None), None);
    }

    #[test]
    fn skipped_sample_keeps_the_port_and_never_scans() {
        let mut reloader = Reloader {
            skip: 2,
            port: Some((true, false)),
            ..Default::default()
        };
        reloader.tick(Some((false, true)));
        assert_eq!((reloader.skip, reloader.seen), (1, 0));
        assert_eq!(reloader.port, Some((false, true)));
        reloader.tick(None);
        assert_eq!(reloader.skip, 0);
        assert_eq!(reloader.seen, 0);
        assert!(reloader.last.is_none());
        // A failed sample does not clear the port.
        assert_eq!(reloader.port, Some((false, true)));
    }

    #[test]
    fn a_glimpse_of_the_desktop_does_not_reload() {
        assert!(!due(SETTLE - 1, None, false));
        assert!(!due(SETTLE - 1, Some(Duration::from_secs(3600)), true));
    }

    #[test]
    fn widget_reloads_when_it_settles_on_screen() {
        assert!(due(SETTLE, None, false));
        // Coming back counts, however short the time since the last reload.
        assert!(due(SETTLE, Some(Duration::from_secs(1)), false));
    }

    #[test]
    fn visible_widget_reloads_once_per_interval() {
        assert!(!due(
            SETTLE + 5,
            Some(INTERVAL - Duration::from_secs(1)),
            false
        ));
        assert!(due(SETTLE + 5, Some(INTERVAL), false));
    }

    #[test]
    fn visible_widget_reloads_at_once_on_a_plug_or_an_unplug() {
        assert!(due(SETTLE + 5, Some(Duration::from_secs(1)), true));
    }
}
