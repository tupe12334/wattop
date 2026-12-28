//! Typed errors the callers can match on with `downcast_ref`.

use std::fmt;

#[derive(Debug)]
pub enum Error {
    /// The IORegistry has no AppleSmartBattery entry (a desktop Mac).
    NoBattery,
    /// An SMC open, call or decode failure, with its message.
    Smc(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NoBattery => f.write_str("no AppleSmartBattery entry (desktop Mac?)"),
            Error::Smc(msg) => f.write_str(msg),
        }
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_texts() {
        assert_eq!(
            Error::NoBattery.to_string(),
            "no AppleSmartBattery entry (desktop Mac?)"
        );
        assert_eq!(
            Error::Smc("SMC call failed".into()).to_string(),
            "SMC call failed"
        );
    }
}
