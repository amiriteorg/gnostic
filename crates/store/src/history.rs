use crate::{Diagnostic, Model};
use gnostic_world::{RunId, Snapshot};

/// Every run made so far. Runs are only ever added.
#[derive(Clone, Debug)]
pub struct History<M: Model> {
    runs: Vec<Snapshot<M::State>>,
}

impl<M: Model> History<M> {
    pub fn new(state: M::State) -> Result<Self, Diagnostic> {
        Ok(Self { runs: vec![M::snapshot(None, state)?] })
    }
    /// Rebuild from recorded runs, refusing altered records, unknown revisions and missing parents.
    pub fn restore(runs: Vec<Snapshot<M::State>>) -> Result<Self, Diagnostic> {
        let refuse = |i: usize, why: &str| Err(Diagnostic::new("runs", format!("run {}: {why}", i + 1)));
        for (i, r) in runs.iter().enumerate() {
            if (r.model.as_str(), r.model_revision, r.time) != (M::NAME, M::REVISION, M::TIME) {
                return refuse(i, &format!("made by {} revision {}", r.model, r.model_revision));
            }
            if !r.is_intact() {
                return refuse(i, "its contents do not match its ID");
            }
            if r.parent.is_some_and(|p| !runs[..i].iter().any(|e| e.run == p)) {
                return refuse(i, "its parent is missing");
            }
            if let Some(d) = M::validate(&r.state).first() {
                return refuse(i, &d.to_string());
            }
        }
        if runs.is_empty() { Err(Diagnostic::new("runs", "none recorded")) } else { Ok(Self { runs }) }
    }
    pub fn runs(&self) -> &[Snapshot<M::State>] {
        &self.runs
    }
    pub fn first(&self) -> &Snapshot<M::State> {
        &self.runs[0]
    }
    pub fn get(&self, id: RunId) -> Option<&Snapshot<M::State>> {
        self.runs.iter().find(|r| r.run == id)
    }
    /// 1-based position, for people.
    pub fn number(&self, id: RunId) -> Option<usize> {
        self.runs.iter().position(|r| r.run == id).map(|i| i + 1)
    }
    /// Start a child run. Repeating an earlier fork returns the run it made.
    pub fn fork(&mut self, parent: RunId, state: M::State) -> Result<RunId, Diagnostic> {
        if self.get(parent).is_none() {
            return Err(Diagnostic::new("parent", "that run is not in this history"));
        }
        let child = M::snapshot(Some(parent), state)?;
        let id = child.run;
        if self.get(id).is_none() {
            self.runs.push(child);
        }
        Ok(id)
    }
}
