#![warn(missing_docs)]

//! DepRadar off-chain toolkit.
//!
//! This crate hosts the crawler and scanner modules that feed findings to the
//! on-chain bounty router (`contracts/deprader_router`). Only the pieces that
//! have landed are wired up here.
//!
//! [`pipeline::scan_lockfile`] is the end-to-end entry point: it parses a
//! project lockfile ([`lockfile`]) and runs the typosquat ([`typosquat`]) and
//! known-vulnerability ([`cve`]) checks over every dependency in it, minus
//! anything accepted in a `.depradarignore` file ([`ignore`]). [`report`]
//! rates each finding's severity and renders the result, e.g. as SARIF.
//! [`behavioral`] analyzes the contents of an unpacked package itself —
//! install-time `setup.py` calls, shipped native binaries, and risky
//! changes between two versions. [`license`] fetches dependency license
//! metadata from registries and flags licenses outside a configurable
//! allowlist ([`LicensePolicy`]).
//!
//! Diagnostics are emitted through the [`tracing`] facade. Call
//! [`init_tracing`] once at process start to install a subscriber; the
//! `RUST_LOG` environment variable takes precedence over the verbosity flags.

pub mod behavioral;
pub mod config;
pub mod crawler;
pub mod cve;
pub mod ignore;
pub mod license;
pub mod lockfile;
pub mod model;
pub mod net;
pub mod pipeline;
pub mod registry;
pub mod report;
pub mod typosquat;

pub use license::LicensePolicy;
pub use pipeline::{scan_lockfile, Report, ScanOptions};
pub mod repo_scan;

use tracing_subscriber::EnvFilter;

/// Verbosity level for diagnostic logging, derived from CLI flags.
///
/// Maps the `--verbose` / `--quiet` flags onto `tracing` filter levels. When
/// `RUST_LOG` is set in the environment it always wins over this setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Verbosity {
    /// `--quiet`: only warnings and errors are shown.
    Quiet,
    /// Default: informational messages are shown.
    #[default]
    Normal,
    /// `--verbose`: debug-level messages (including request logs) are shown.
    Verbose,
}

impl Verbosity {
    /// Builds a [`Verbosity`] from the `--verbose` and `--quiet` CLI flags.
    ///
    /// `verbose` takes precedence if both flags are supplied.
    pub fn from_flags(verbose: bool, quiet: bool) -> Self {
        if verbose {
            Verbosity::Verbose
        } else if quiet {
            Verbosity::Quiet
        } else {
            Verbosity::Normal
        }
    }

    /// The default filter directive used when `RUST_LOG` is unset.
    pub fn default_filter(&self) -> &'static str {
        match self {
            Verbosity::Quiet => "warn",
            Verbosity::Normal => "info",
            Verbosity::Verbose => "debug",
        }
    }
}

/// Installs the global `tracing` subscriber for the process.
///
/// The subscriber writes to stderr and filters events using an
/// [`EnvFilter`]. If the `RUST_LOG` environment variable is set, it is
/// honored verbatim; otherwise the filter falls back to the level implied by
/// `verbosity` (see [`Verbosity::default_filter`]).
///
/// Calling this more than once is harmless: subsequent calls are ignored
/// because the global subscriber can only be set once.
///
/// # Example
///
/// ```no_run
/// use depradar::{init_tracing, Verbosity};
///
/// init_tracing(Verbosity::from_flags(true, false));
/// ```
pub fn init_tracing(verbosity: Verbosity) {
    let filter = match EnvFilter::try_from_default_env() {
        Ok(filter) => filter,
        Err(_) => EnvFilter::new(verbosity.default_filter()),
    };

    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .try_init();
}

/// Convenience wrapper around [`init_tracing`] taking the raw CLI flags.
///
/// Equivalent to `init_tracing(Verbosity::from_flags(verbose, quiet))`.
pub fn init_logging(verbose: bool, quiet: bool) {
    init_tracing(Verbosity::from_flags(verbose, quiet));
}