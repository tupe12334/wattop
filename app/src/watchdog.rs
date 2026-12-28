//! Detects a loop that stopped sending ticks.

use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

/// Waits for a tick on `rx` within `limit`, again and again.
///
/// A tick resets the wait. When no tick comes in time, `on_stall` runs once and this returns.
/// When every sender is gone, this returns without calling `on_stall`.
pub fn watch(rx: Receiver<()>, limit: Duration, on_stall: impl FnOnce()) {
    loop {
        match rx.recv_timeout(limit) {
            Ok(()) => {}
            Err(RecvTimeoutError::Timeout) => {
                on_stall();
                return;
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn stall_calls_on_stall_once() {
        // Keep `tx` alive, so only the timeout can end the wait.
        let (_tx, rx) = mpsc::channel();
        let mut calls = 0;
        watch(rx, Duration::from_millis(10), || calls += 1);
        assert_eq!(calls, 1);
    }

    #[test]
    fn ticks_do_not_call_on_stall() {
        let (tx, rx) = mpsc::channel();
        for _ in 0..3 {
            tx.send(()).unwrap();
        }
        // Drop the sender after the ticks: the wait ends without a stall.
        drop(tx);
        let mut calls = 0;
        watch(rx, Duration::from_secs(3600), || calls += 1);
        assert_eq!(calls, 0);
    }

    #[test]
    fn closed_channel_does_not_call_on_stall() {
        let (tx, rx) = mpsc::channel::<()>();
        drop(tx);
        let mut calls = 0;
        watch(rx, Duration::from_secs(3600), || calls += 1);
        assert_eq!(calls, 0);
    }
}
