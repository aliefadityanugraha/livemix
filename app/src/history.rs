//! Snapshot-based Undo/Redo history for switcher configuration edits
//! (categories, overlay settings, input order/titles/positions/layers).
use crate::model::{InputCategory, Overlay, Position};

const MAX_UNDO: usize = 30;

#[derive(Clone, Debug)]
pub struct InputSnapshot {
    pub id: u32,
    pub title: String,
    pub category: Option<u8>,
    pub place: Position,
    pub collapsed: bool,
    pub loop_on: bool,
    pub audio_on: bool,
}

#[derive(Clone, Debug)]
pub struct SwitcherSnapshot {
    pub label: String,
    pub categories: Vec<InputCategory>,
    pub inputs: Vec<InputSnapshot>,
    pub overlays: Vec<Overlay>,
}

#[derive(Clone, Debug, Default)]
pub struct UndoStack {
    undo: Vec<SwitcherSnapshot>,
    redo: Vec<SwitcherSnapshot>,
}

impl UndoStack {
    pub fn push(&mut self, snap: SwitcherSnapshot) {
        self.redo.clear();
        if self.undo.len() >= MAX_UNDO {
            self.undo.remove(0);
        }
        self.undo.push(snap);
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self, current: SwitcherSnapshot) -> Option<SwitcherSnapshot> {
        let prev = self.undo.pop()?;
        let label = prev.label.clone();
        self.redo.push(SwitcherSnapshot { label, ..current });
        Some(prev)
    }

    pub fn redo(&mut self, current: SwitcherSnapshot) -> Option<SwitcherSnapshot> {
        let next = self.redo.pop()?;
        let label = next.label.clone();
        self.undo.push(SwitcherSnapshot { label, ..current });
        Some(next)
    }

    pub fn undo_label(&self) -> Option<&str> {
        self.undo.last().map(|s| s.label.as_str())
    }

    pub fn redo_label(&self) -> Option<&str> {
        self.redo.last().map(|s| s.label.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(label: &str, name: &str) -> SwitcherSnapshot {
        SwitcherSnapshot {
            label: label.into(),
            categories: vec![InputCategory {
                name: name.into(),
                color: [1, 2, 3],
                kind_filter: 0,
                name_contains: String::new(),
                description: String::new(),
                is_all: false,
            }],
            inputs: Vec::new(),
            overlays: Vec::new(),
        }
    }

    #[test]
    fn undo_and_redo_roundtrip() {
        let mut stack = UndoStack::default();
        stack.push(snap("Rename Category", "OLD"));
        let cur = snap("current", "NEW");
        let back = stack.undo(cur).unwrap();
        assert_eq!(back.categories[0].name, "OLD");
        let fwd = stack.redo(back).unwrap();
        assert_eq!(fwd.categories[0].name, "NEW");
    }
}
