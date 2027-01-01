//! Boundaries between recorded game steps (REQ-INPUT-020).

use serde::{Deserialize, Serialize};
use std::sync::Arc;
use vibe_core::WindowReport;

/// The result of a particular request, even across restarts of the same recording.
/// Keep it with the work, never reconstruct it from the name of the destination.
#[derive(Clone, Debug)]
pub struct InputVisit(Arc<()>);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Wait {
    pub step: u64,
    pub destination: String,
    occurrence: u64,
}

pub(crate) fn validate(waits: &[Wait], count: u64) -> Result<(), String> {
    let mut previous = None;
    for (index, wait) in waits.iter().enumerate() {
        if wait.destination.trim().is_empty() || wait.occurrence != index as u64 {
            return Err(format!(
                "invalid destination or occurrence at step {}",
                wait.step
            ));
        }
        if wait.step >= count || previous.is_some_and(|step| step >= wait.step) {
            return Err(format!(
                "out of order or no following step at {} ({})",
                wait.step, wait.destination
            ));
        }
        previous = Some(wait.step);
    }
    Ok(())
}

#[derive(Debug)]
struct Pending {
    visit: InputVisit,
    wait: Wait,
    ready: bool,
    entered: bool,
}

/// The loads of one run. Declare one destination for all prerequisites of a step.
/// Declare it even if already ready. Finish it only after **all** its work is ready.
/// Use the visit returned by the original request, including in failure callbacks.
#[derive(Default, Debug)]
pub struct InputLoads {
    pub(crate) enabled: bool,
    finished: bool,
    next: u64,
    occurrence: u64,
    pending: Option<Pending>,
    failure: Option<String>,
    live: Vec<WindowReport>,
    waiting: bool,
    /// This frame is the first one of a load, or the step of a load without a wait.
    enters: bool,
}

impl InputLoads {
    pub(crate) fn new() -> Self {
        Self {
            enabled: true,
            ..Self::default()
        }
    }

    /// Declare the load before the next game step, possibly before step zero.
    /// A second request for the same step fails the run. Use a stable nonempty name.
    pub fn request(&mut self, destination: &str) -> InputVisit {
        let visit = InputVisit(Arc::new(()));
        if !self.enabled || self.failure.is_some() {
            return visit;
        }
        if self.finished {
            self.reject(destination, "unexpected wait after the last step");
            return visit;
        }
        if self.pending.is_some() {
            self.reject(destination, "duplicate wait");
            return visit;
        }
        let wait = Wait {
            step: self.next,
            destination: destination.into(),
            occurrence: self.occurrence,
        };
        self.pending = Some(Pending {
            visit: visit.clone(),
            wait,
            ready: false,
            entered: false,
        });
        if destination.trim().is_empty() {
            self.reject(destination, "missing destination");
        }
        visit
    }

    /// Resume at the next input phase. Failure in the meantime takes precedence.
    pub fn ready(&mut self, visit: &InputVisit) {
        if let Some(pending) = self
            .pending
            .as_mut()
            .filter(|p| Arc::ptr_eq(&p.visit.0, &visit.0))
        {
            pending.ready = true;
        }
    }

    /// Fail or cancel this load. A result from any earlier visit is ignored.
    pub fn fail(&mut self, visit: &InputVisit, reason: &str) {
        if let Some(pending) = self
            .pending
            .as_ref()
            .filter(|p| Arc::ptr_eq(&p.visit.0, &visit.0))
        {
            self.reject(&pending.wait.destination.clone(), reason);
        }
    }

    /// Reports for the loading view alone this frame, including fresh Quit input.
    /// None on a game step. Feed devices through the window's normal InputGate.
    #[must_use]
    pub fn loading_input(&self) -> Option<&[WindowReport]> {
        self.waiting.then_some(&self.live)
    }

    /// The interrupted step, destination when known, and reason.
    #[must_use]
    pub fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
    }

    pub(crate) fn reject(&mut self, name: &str, reason: &str) {
        self.waiting = false;
        self.failure
            .get_or_insert_with(|| format!("step {} ({name}): {reason}", self.next));
    }

    pub(crate) fn finish(&mut self) {
        self.finished = self.enabled;
    }

    pub(crate) fn was_started(&self) -> bool {
        self.enabled || self.finished
    }

    pub(crate) fn stop(&mut self) {
        self.finish();
        if let Some(pending) = self.pending.take() {
            self.reject(&pending.wait.destination, "stopped");
        }
        self.waiting = false;
        self.enabled = false;
    }

    pub(crate) fn check(&mut self, expected: Option<&Wait>) {
        match (self.pending.as_ref().map(|p| &p.wait), expected) {
            (Some(actual), None) => self.reject(&actual.destination.clone(), "unexpected wait"),
            (None, Some(w)) => self.reject(&w.destination, "missing wait"),
            (Some(actual), Some(w)) if actual != w => self.reject(
                &w.destination,
                &format!("wrong wait for {}", actual.destination),
            ),
            _ => {}
        }
    }

    pub(crate) fn enter(&mut self) -> bool {
        self.live.clear();
        self.waiting = self.pending.as_ref().is_some_and(|p| !p.ready);
        self.enters = self
            .pending
            .as_mut()
            .is_some_and(|p| !std::mem::replace(&mut p.entered, true));
        self.enters
    }

    pub(crate) fn enters(&self) -> bool {
        self.enters
    }

    pub(crate) fn waiting(&self) -> bool {
        self.waiting
    }

    pub(crate) fn collect(&mut self, reports: Vec<WindowReport>) {
        self.live = reports;
    }

    pub(crate) fn advance(&mut self) -> Option<Wait> {
        self.next += 1;
        self.take_wait()
    }

    pub(crate) fn take_wait(&mut self) -> Option<Wait> {
        let p = self.pending.take()?;
        self.occurrence += 1;
        Some(p.wait)
    }
}
