use std::fmt;
use std::path::PathBuf;
use std::process::{Command, ExitStatus};

fn main() {
    if let Err(err) = swift_bridge() {
        eprintln!("error [{}]: {err}", err.code());
        std::process::exit(1);
    }
    tauri_build::build()
}

/// Why the Swift bridge did not build. `main` prints it.
enum BuildError {
    /// Cargo did not set a variable that every build script gets.
    Env {
        name: &'static str,
        source: std::env::VarError,
    },
    /// The command could not start, for example because `xcrun` is missing.
    Start {
        command: String,
        source: std::io::Error,
    },
    /// The command ran and exited with an error. `stderr` is empty when the output streamed.
    Failed {
        command: String,
        status: ExitStatus,
        stderr: String,
    },
    /// The command ran and printed nothing.
    Empty { command: String },
}

const INSTALL: &str = "install the Xcode command line tools with `xcode-select --install`";

impl BuildError {
    /// A fixed code to search for in a build log.
    fn code(&self) -> &'static str {
        match self {
            Self::Env { .. } => "bridge-env",
            Self::Start { .. } => "bridge-start",
            Self::Failed { .. } => "bridge-failed",
            Self::Empty { .. } => "bridge-empty",
        }
    }
}

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Env { name, source } => {
                write!(
                    f,
                    "could not read `{name}`: {source}. Cargo sets it, so build with `cargo build`."
                )
            }
            Self::Start { command, source } => {
                write!(
                    f,
                    "could not start `{command}`: {source}. Next step: {INSTALL}."
                )
            }
            Self::Failed {
                command,
                status,
                stderr,
            } => {
                // The status names the exit code, or the signal that killed the command.
                write!(f, "`{command}` failed with {status}.")?;
                if stderr.is_empty() && status.code().is_none() {
                    write!(f, " Something stopped it, so run the build again.")?;
                } else if stderr.is_empty() {
                    write!(f, " Read the output above for the cause.")?;
                } else if stderr.ends_with('.') {
                    write!(f, " {stderr}")?;
                } else {
                    write!(f, " {stderr}.")?;
                }
                write!(f, " If the tools are missing, {INSTALL}.")
            }
            Self::Empty { command } => {
                write!(
                    f,
                    "`{command}` printed nothing. If the tools are missing, {INSTALL}."
                )
            }
        }
    }
}

/// Compiles the Swift files into a static library and links it into the app.
/// WidgetKit and the custom menu-bar item have no C API, so the app reaches them through Swift.
fn swift_bridge() -> Result<(), BuildError> {
    const SOURCES: [&str; 2] = ["swift/WidgetBridge.swift", "swift/StatusBar.swift"];
    const SWIFTC: &str = "xcrun swiftc";
    for source in SOURCES {
        println!("cargo:rerun-if-changed={source}");
    }
    let env =
        |name: &'static str| std::env::var(name).map_err(|source| BuildError::Env { name, source });
    let out = PathBuf::from(env("OUT_DIR")?);
    let lib = out.join("libwattopbridge.a");
    // Swift names the Rust `aarch64` arch `arm64`. Other arches have the same name.
    let arch = match env("CARGO_CFG_TARGET_ARCH")?.as_str() {
        "aarch64" => "arm64".to_string(),
        other => other.to_string(),
    };
    let target = format!("{arch}-apple-macos10.15");
    // The app runs from macOS 10.15. WidgetKit starts at macOS 11 and is linked weakly.
    let status = Command::new("xcrun")
        .args([
            "swiftc",
            "-O",
            "-whole-module-optimization",
            "-parse-as-library",
            "-emit-library",
            "-static",
        ])
        .args(["-module-name", "WattopBridge"])
        .args(["-target", &target])
        .args(SOURCES)
        .arg("-o")
        .arg(&lib)
        .status()
        .map_err(|source| BuildError::Start {
            command: SWIFTC.to_string(),
            source,
        })?;
    // The compiler output streams to the terminal, so there is no stderr to show here.
    if !status.success() {
        return Err(BuildError::Failed {
            command: SWIFTC.to_string(),
            status,
            stderr: String::new(),
        });
    }

    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=wattopbridge");
    // The Swift runtime ships with macOS. The linker needs the SDK and toolchain stubs.
    let xcrun = |args: &[&str]| -> Result<String, BuildError> {
        let command = format!("xcrun {}", args.join(" "));
        let out = Command::new("xcrun")
            .args(args)
            .output()
            .map_err(|source| BuildError::Start {
                command: command.clone(),
                source,
            })?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(BuildError::Failed {
                command,
                status: out.status,
                stderr,
            });
        }
        let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if text.is_empty() {
            return Err(BuildError::Empty { command });
        }
        Ok(text)
    };
    let sdk = xcrun(&["--show-sdk-path"])?;
    println!("cargo:rustc-link-search=native={sdk}/usr/lib/swift");
    if let Some(bin) = PathBuf::from(xcrun(&["-f", "swiftc"])?).parent() {
        let toolchain = bin.join("../lib/swift/macosx");
        println!("cargo:rustc-link-search=native={}", toolchain.display());
    }
    println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
    Ok(())
}
