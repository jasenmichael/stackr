//! Error type for stackr-core.

use std::path::PathBuf;

/// Errors returned by stackr-core.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("I/O error at {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("{0}")]
    Io2(#[from] std::io::Error),
    #[error("invalid settings file {path}: {message}")]
    Settings { path: PathBuf, message: String },
    #[error("invalid state file {path}: {message}")]
    State { path: PathBuf, message: String },
    #[error("unknown app '{id}'{}", did_you_mean(.suggestion))]
    UnknownApp {
        id: String,
        suggestion: Option<String>,
    },
    #[error("app '{id}' is invalid: {}", .errors.join("; "))]
    InvalidApp { id: String, errors: Vec<String> },
    #[error("dependency cycle: {}", .0.join(" -> "))]
    Cycle(Vec<String>),
    #[error("cannot {action} '{id}': enabled apps depend on it: {}. Use --cascade to include them.", .dependents.join(", "))]
    HasDependents {
        action: &'static str,
        id: String,
        dependents: Vec<String>,
    },
    #[error("another stackr is running (pid {pid})")]
    Locked { pid: String },
    #[error("'{0}' is not a core app")]
    NotCoreApp(String),
    #[error("network error: {0}")]
    Network(String),
    #[error("{0}")]
    Other(String),
}

fn did_you_mean(s: &Option<String>) -> String {
    match s {
        Some(s) => format!(" (did you mean '{s}'?)"),
        None => String::new(),
    }
}

impl Error {
    pub(crate) fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Error::Io {
            path: path.into(),
            source,
        }
    }
}

/// Result alias.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Extension to attach a path to io errors.
pub(crate) trait IoContext<T> {
    fn at(self, path: impl Into<PathBuf>) -> Result<T>;
}

impl<T> IoContext<T> for std::io::Result<T> {
    fn at(self, path: impl Into<PathBuf>) -> Result<T> {
        self.map_err(|e| Error::io(path, e))
    }
}
