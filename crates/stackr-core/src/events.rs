//! Execution events streamed to frontends (§10.2).

use crate::plan::{Action, StepStatus};
use serde::Serialize;
use std::time::Duration;

/// Which output stream a line came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Stream {
    Stdout,
    Stderr,
}

/// An event during plan execution.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Event {
    StepStarted {
        index: usize,
        app: String,
        action: Action,
        command: String,
    },
    Output {
        app: String,
        line: String,
        stream: Stream,
    },
    PathRefreshed {
        changed: bool,
        warning: Option<String>,
    },
    StepFinished {
        index: usize,
        app: String,
        action: Action,
        status: StepStatus,
        message: Option<String>,
        #[serde(with = "dur_ms")]
        duration: Duration,
    },
    Warning {
        message: String,
    },
    PlanFinished {
        ok: usize,
        failed: usize,
        skipped: usize,
    },
}

mod dur_ms {
    pub fn serialize<S: serde::Serializer>(
        d: &std::time::Duration,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        s.serialize_u64(d.as_millis() as u64)
    }
}

/// Receives events. The CLI prints them; a future API streams them over SSE.
pub trait EventSink {
    fn event(&mut self, event: &Event);
}

/// Sink that discards everything.
pub struct NullSink;
impl EventSink for NullSink {
    fn event(&mut self, _: &Event) {}
}

/// Sink that collects events (useful for tests).
#[derive(Default)]
pub struct VecSink(pub Vec<Event>);
impl EventSink for VecSink {
    fn event(&mut self, e: &Event) {
        self.0.push(e.clone());
    }
}

impl<F: FnMut(&Event)> EventSink for F {
    fn event(&mut self, e: &Event) {
        self(e)
    }
}
