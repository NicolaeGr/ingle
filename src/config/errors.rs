use std::{
    error::Error,
    fmt::{self, Debug},
    time::Duration,
};

use thiserror::Error;
use toml::de;

#[derive(Debug, Error)]
pub(crate) enum LoadError {
    #[error("failed to read `{path}`")]
    Io {
        path: std::path::PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to parse config")]
    Parse(#[from] de::Error),
    #[error("failed to validate config")]
    Validate(#[from] ConfigValidationError),
}

#[derive(Debug)]
pub(crate) struct ConfigValidationError {
    pub(crate) issues: Vec<ValidationIssue>,
}

impl fmt::Display for ConfigValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "invalid server configuration:")?;
        for issue in &self.issues {
            writeln!(f, "  - {issue}")?;
            let mut current = issue.source();
            while let Some(cause) = current {
                writeln!(f, "    caused by: {cause}")?;
                current = cause.source();
            }
        }
        Ok(())
    }
}

impl std::error::Error for ConfigValidationError {}

#[derive(Debug, thiserror::Error, PartialEq)]
pub(crate) enum ValidationIssue {
    #[error("name must match the pattern [a-z][a-z0-9_-]*")]
    InvalidName,

    #[error("dir cannot be empty")]
    EmptyDir,

    #[error("command cannot be empty")]
    EmptyExecCommand,

    #[error("stop command cannot be empty")]
    EmptyStopCommand,

    #[error("stop timeout must be greater then zero")]
    ZeroStopTimeout,

    #[error("ready pattern cannot match an empty line")]
    ReadyPatternMatchesEmpty,

    #[error("ready pattern should be valid regex expression")]
    InvalidReadyPattern(#[from] regex::Error),

    #[error("backoff initial delay must be greater than zero")]
    ZeroInitialBackoff,

    #[error("backoff max delay must be greater than zero")]
    ZeroMaxBackoff,

    #[error("backoff initial delay ({initial:?}) cannot exceed max delay ({max:?})")]
    InitialExceedsMaxBackoff { initial: Duration, max: Duration },

    #[error("backoff max_crashes must be greater than zero")]
    ZeroMaxCrashes,

    #[error("backoff window must be greater than zero")]
    ZeroBackoffWindow,

    #[error("missing field {0:?} required for the selected policy")]
    MissingBackoffField(&'static str),
}
