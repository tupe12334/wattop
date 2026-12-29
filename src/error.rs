//! Typed errors the callers can match on, and the texts they show.

use std::error::Error as StdError;
use std::fmt;

#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// The IORegistry has no AppleSmartBattery entry (a desktop Mac).
    NoBattery,
    /// `IOServiceMatching(AppleSMC)` returned no dictionary.
    SmcMatch,
    /// No `AppleSMC` service exists in the IORegistry.
    SmcNotFound,
    /// `IOServiceOpen(AppleSMC)` failed with this `kern_return_t`.
    SmcOpen(i32),
    /// The SMC call itself failed with this `kern_return_t`.
    SmcCall(i32),
    /// The SMC returned this non-zero result code.
    SmcResult(u8),
    /// This SMC key is not 4 bytes.
    SmcKey(String),
    /// This SMC value type is not supported.
    SmcType(u32),
    /// An SMC "flt " value has this many bytes, not 4.
    SmcLength(usize),
    /// Reading one SMC key failed.
    SmcRead { key: String, cause: Box<Error> },
}

impl Error {
    /// A short stable code that a user can quote in a bug report.
    pub fn code(&self) -> &'static str {
        match self {
            Error::NoBattery => "NO_BATTERY",
            Error::SmcMatch => "SMC_MATCH",
            Error::SmcNotFound => "SMC_NOT_FOUND",
            Error::SmcOpen(_) => "SMC_OPEN",
            Error::SmcCall(_) => "SMC_CALL",
            Error::SmcResult(_) => "SMC_RESULT",
            Error::SmcKey(_) => "SMC_KEY",
            Error::SmcType(_) => "SMC_TYPE",
            Error::SmcLength(_) => "SMC_LENGTH",
            // The cause says more than "a read failed". The text names the key.
            Error::SmcRead { cause, .. } => cause.code(),
        }
    }

    /// Says which SMC key the failed read was for.
    pub(crate) fn for_key(self, key: &str) -> Error {
        Error::SmcRead {
            key: key.to_string(),
            cause: Box::new(self),
        }
    }

    /// The dashboard hint for a failed SMC open. A missing SMC gives none: ioreg values are the normal fallback there.
    pub fn power_hint(&self) -> Option<String> {
        if matches!(self, Error::SmcNotFound) {
            return None;
        }
        Some(format!("no live power [{}]", self.code()))
    }

    /// The exit message for a failed SMC open. A missing SMC gives one only in debug.
    pub fn power_notice(&self, debug: bool) -> Option<String> {
        if !debug && matches!(self, Error::SmcNotFound) {
            return None;
        }
        let next = if debug {
            format!("Cause: {self}")
        } else {
            "Run wattop again. If there is still no live power, run `WATTOP_DEBUG=1 wattop` to see the cause."
                .to_string()
        };
        Some(format!(
            "note: no live power [{}]: wattop cannot use the power sensor. \
             It shows only the battery data, if this Mac has a battery. \
             No electrons were harmed. {next}",
            self.code()
        ))
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NoBattery => f.write_str("no AppleSmartBattery entry (desktop Mac?)"),
            Error::SmcMatch => f.write_str("IOServiceMatching(AppleSMC) failed"),
            Error::SmcNotFound => f.write_str("AppleSMC service not found"),
            Error::SmcOpen(kr) => write!(f, "IOServiceOpen(AppleSMC) failed: {kr:#x}"),
            Error::SmcCall(kr) => write!(f, "SMC call failed: {kr:#x}"),
            Error::SmcResult(n) => write!(f, "SMC result code {n}"),
            Error::SmcKey(key) => write!(f, "SMC key must be 4 bytes: {key}"),
            Error::SmcType(t) => write!(f, "unsupported SMC type {:?}", t.to_be_bytes()),
            Error::SmcLength(n) => write!(f, "flt needs 4 bytes, got {n}"),
            Error::SmcRead { key, cause } => write!(f, "{key}: {cause}"),
        }
    }
}

// No `source()`: `SmcRead` already shows its cause, and `{:#}` would print it twice.
impl StdError for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_texts() {
        for (err, text) in [
            (
                Error::NoBattery,
                "no AppleSmartBattery entry (desktop Mac?)",
            ),
            (Error::SmcMatch, "IOServiceMatching(AppleSMC) failed"),
            (Error::SmcNotFound, "AppleSMC service not found"),
            (
                Error::SmcOpen(-536870206),
                "IOServiceOpen(AppleSMC) failed: 0xe00002c2",
            ),
            (Error::SmcResult(132), "SMC result code 132"),
            (
                Error::SmcLength(3).for_key("PDTR"),
                "PDTR: flt needs 4 bytes, got 3",
            ),
        ] {
            assert_eq!(format!("{:#}", anyhow::Error::from(err)), text);
        }
    }

    #[test]
    fn power_texts_show_the_code_and_hide_the_cause_until_debug() {
        assert_eq!(Error::SmcNotFound.power_notice(false), None);
        let missing = Error::SmcNotFound.power_notice(true).unwrap();
        // The text must also be true when there is no sensor, so it does not say "open".
        assert!(missing.contains("[SMC_NOT_FOUND]: wattop cannot use the power sensor."));
        assert_eq!(Error::SmcNotFound.power_hint(), None);
        let open = Error::SmcOpen(1);
        assert!(open.power_hint().unwrap().contains("[SMC_OPEN]"));
        let plain = open.power_notice(false).unwrap();
        assert!(plain.contains("[SMC_OPEN]") && !plain.contains("0x1"));
        assert!(open.power_notice(true).unwrap().contains("0x1"));
        assert_eq!(Error::SmcResult(132).for_key("PDTR").code(), "SMC_RESULT");
    }
}
