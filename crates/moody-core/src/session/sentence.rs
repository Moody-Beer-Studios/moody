//! What one sentence said to Moody did, as one step (the design page's `agent`): its
//! actions run one by one, as each would on its own, and their steps are joined after.

use super::{Selection, Session, Step};
use moody_model::{ConversationId, Target};

/// Where a step is that was made earlier in this run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepIs {
    /// Done, and how many were made after it.
    Done(usize),
    /// Taken back: with undo, or alone.
    TakenBack,
    /// Let go from the history, or dropped by an edit made after it was undone.
    Gone,
}

impl Session {
    /// The newest step's number, 0 before the first: what is made from here on has a
    /// higher one.
    pub fn newest_step(&self) -> u64 {
        self.undo.last().map_or(0, |s| s.id)
    }

    pub fn step_is(&self, id: u64) -> StepIs {
        if self.taken_back(id).is_some() || self.redo.iter().any(|s| s.id == id) {
            return StepIs::TakenBack;
        }
        self.undo.iter().rev().position(|s| s.id == id).map_or(StepIs::Gone, StepIs::Done)
    }

    /// Makes one step called `title` of those made after the step `from`, and says its
    /// number. Undoing it brings back `selection`, or with none what was selected before
    /// the first of them. None when there is none, or when one of them is outside the
    /// document, which only crosses on its own.
    pub fn join_since(&mut self, from: u64, title: &str, selection: Option<Selection>) -> Option<u64> {
        self.commit_preview();
        let first = self.undo.iter().rposition(|s| s.id <= from).map_or(0, |n| n + 1);
        if first == self.undo.len() || self.undo[first..].iter().any(|s| s.outside.is_some()) {
            return None;
        }
        let steps = self.undo.split_off(first);
        // Saved between two of them: that place is no longer on the history.
        if steps[..steps.len() - 1].iter().any(|s| self.saved_step == Some(s.id)) {
            self.saved_step = None;
        }
        // As in a macro: taken back last step first, so what the first of them found stands.
        let mut comments: Vec<(ConversationId, Target)> = Vec::new();
        let mut states = Vec::new();
        for step in steps.iter().rev() {
            for (id, on) in &step.comments {
                comments.retain(|(c, _)| c != id);
                comments.push((*id, on.clone()));
            }
            for (fx, state) in &step.states {
                states.retain(|(f, _)| f != fx);
                states.push((*fx, state.clone()));
            }
        }
        let (id, made) = steps.last().map_or((0, 0), |s| (s.id, s.made));
        let selection = selection.unwrap_or_else(|| steps[0].selection.clone());
        let alone_of = steps.iter().flat_map(|s| s.alone_of.iter().copied()).collect();
        let ops = steps.into_iter().rev().flat_map(|s| s.ops).collect();
        self.undo.push(Step { title: title.into(), ops, selection, comments, outside: None, states, made, id, alone_of });
        // Its size is not what its last part was measured as.
        self.step_bytes.remove(&id);
        self.fit_history();
        Some(id)
    }
}
