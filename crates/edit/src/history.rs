//! Undo and redo. Each step keeps the content and the selection from
//! before and after a command; since the content shares what did not
//! change, a step costs little more than what the command changed.

use crate::content::Content;
use crate::selection::Selection;

/// The most steps kept for undo; older ones are dropped.
pub const MAX_UNDO_STEPS: usize = 1000;

/// What undo and redo bring back.
#[derive(Debug, Clone)]
pub(crate) struct Snapshot {
    pub(crate) content: Content,
    pub(crate) selection: Selection,
    /// The revision of the content: equal revisions, equal content.
    pub(crate) revision: u64,
}

/// One undoable step: one command, or a group of them.
#[derive(Debug, Clone)]
struct Step {
    label: String,
    before: Snapshot,
    after: Snapshot,
}

/// An open group: commands that become one step when it closes.
#[derive(Debug)]
struct Open {
    label: String,
    before: Snapshot,
    depth: usize,
    changed: bool,
}

/// The undo and redo lists.
#[derive(Debug, Default)]
pub(crate) struct History {
    undo: Vec<Step>,
    redo: Vec<Step>,
    open: Option<Open>,
}

impl History {
    /// Records a command that changed the content. In an open group it
    /// only marks the group as changed.
    pub(crate) fn record(&mut self, label: &str, before: Snapshot, after: Snapshot) {
        if let Some(open) = &mut self.open {
            open.changed = true;
            return;
        }
        self.push(Step {
            label: label.to_owned(),
            before,
            after,
        });
    }

    fn push(&mut self, step: Step) {
        self.redo.clear();
        self.undo.push(step);
        if self.undo.len() > MAX_UNDO_STEPS {
            self.undo.remove(0);
        }
    }

    /// Opens a group, or nests one in the open group.
    pub(crate) fn begin(&mut self, label: &str, now: Snapshot) {
        match &mut self.open {
            Some(open) => open.depth += 1,
            None => {
                self.open = Some(Open {
                    label: label.to_owned(),
                    before: now,
                    depth: 1,
                    changed: false,
                });
            }
        }
    }

    /// Closes the innermost group. When the outermost closes and anything
    /// changed, the group becomes one step. Returns `false` when no group
    /// was open.
    pub(crate) fn end(&mut self, now: Snapshot) -> bool {
        let Some(open) = &mut self.open else {
            return false;
        };
        open.depth -= 1;
        if open.depth > 0 {
            return true;
        }
        if let Some(open) = self.open.take()
            && open.changed
        {
            self.push(Step {
                label: open.label,
                before: open.before,
                after: now,
            });
        }
        true
    }

    /// Drops the open group, returning the state from before it.
    pub(crate) fn cancel(&mut self) -> Option<Snapshot> {
        self.open.take().map(|open| open.before)
    }

    /// Whether a group is open.
    pub(crate) fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// The state before the last step, which moves to the redo list.
    pub(crate) fn undo(&mut self) -> Option<Snapshot> {
        let step = self.undo.pop()?;
        let before = step.before.clone();
        self.redo.push(step);
        Some(before)
    }

    /// The state after the last undone step, which moves back.
    pub(crate) fn redo(&mut self) -> Option<Snapshot> {
        let step = self.redo.pop()?;
        let after = step.after.clone();
        self.undo.push(step);
        Some(after)
    }

    /// The label of the step undo would take back.
    pub(crate) fn undo_label(&self) -> Option<&str> {
        self.undo.last().map(|s| s.label.as_str())
    }

    /// The label of the step redo would bring back.
    pub(crate) fn redo_label(&self) -> Option<&str> {
        self.redo.last().map(|s| s.label.as_str())
    }
}
