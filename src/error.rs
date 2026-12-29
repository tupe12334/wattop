//! Typed errors the callers can match on with `downcast_ref`.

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
    /// `IOServiceOpen(AppleSMC)` failed, with its message.
    SmcOpen(String),
    /// The SMC call itself failed, with its message.
    SmcCall(String),
    /// The SMC returned a non-zero result code, with its message.
    SmcResult(String),
    /// The SMC key is not 4 bytes, with its message.
    SmcKey(String),
    /// The SMC value type is not supported, with its message.
    SmcType(String),
    /// The SMC value has the wrong length, with its message.
    SmcLength(String),
    /// Reading one SMC key failed. `source` is the decode error.
    SmcRead {
        key: String,
        source: Box<dyn StdError + Send + Sync>,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NoBattery => f.write_str("no AppleSmartBattery entry (desktop Mac?)"),
            Error::SmcMatch => f.write_str("IOServiceMatching(AppleSMC) failed"),
            Error::SmcNotFound => f.write_str("AppleSMC service not found"),
            Error::SmcOpen(msg)
            | Error::SmcCall(msg)
            | Error::SmcResult(msg)
            | Error::SmcKey(msg)
            | Error::SmcType(msg)
            | Error::SmcLength(msg) => f.write_str(msg),
            Error::SmcRead { key, .. } => f.write_str(key),
        }
    }
}

impl StdError for Error {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match self {
            Error::SmcRead { source, .. } => Some(source.as_ref()),
            _ => None,
        }
    }
}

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
            Error::SmcMatch.to_string(),
            "IOServiceMatching(AppleSMC) failed"
        );
        assert_eq!(Error::SmcNotFound.to_string(), "AppleSMC service not found");
        assert_eq!(
            Error::SmcCall("SMC call failed".into()).to_string(),
            "SMC call failed"
        );
        assert_eq!(
            Error::SmcResult("SMC result code 1".into()).to_string(),
            "SMC result code 1"
        );
        assert_eq!(
            Error::SmcRead {
                key: "PDTR".into(),
                source: Box::new(Error::SmcType("unsupported SMC type".into())),
            }
            .to_string(),
            "PDTR"
        );
        let shown = format!(
            "{:#}",
            anyhow::Error::from(Error::SmcRead {
                key: "PDTR".into(),
                source: Box::new(Error::SmcType("unsupported SMC type".into())),
            })
        );
        assert_eq!(shown, "PDTR: unsupported SMC type");
    }

    #[test]
    fn smc_read_keeps_source() {
        let err = Error::SmcRead {
            key: "PDTR".into(),
            source: Box::new(Error::SmcLength("flt needs 4 bytes, got 3".into())),
        };
        let src = err.source().expect("source kept");
        assert_eq!(src.to_string(), "flt needs 4 bytes, got 3");
        assert!(matches!(
            src.downcast_ref::<Error>(),
            Some(Error::SmcLength(_))
        ));
    }
}
