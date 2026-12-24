use std::ops::Range;
use std::time::{Duration, Instant};

const MAX_ENTRIES: usize = 100;
/// Typing pauses longer than this start a new undo step.
const TYPING_TIMEOUT: Duration = Duration::from_millis(600);

/// Text plus selection at one point in an edit session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub content: String,
    pub selection: Range<usize>,
    pub reversed: bool,
}

/// Undo/redo stacks of text snapshots. Record the state before each edit; undo and redo swap the
/// current state with the one on top of the corresponding stack.
#[derive(Debug, Default)]
pub struct History {
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    /// Cursor offset and time right after the last coalescible typed character, if the previous
    /// edit was one.
    typing_end: Option<(usize, Instant)>,
}

impl History {
    /// Records `before` as an undo step and drops any redo steps.
    pub fn record(&mut self, before: Snapshot) {
        self.typing_end = None;
        if self
            .undo
            .last()
            .is_some_and(|last| last.content == before.content)
        {
            self.redo.clear();
            return;
        }
        self.undo.push(before);
        if self.undo.len() > MAX_ENTRIES {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Like [`record`](Self::record) for inserting `inserted` at the cursor in `before`. Characters
    /// typed one at a time at the cursor join the previous step until typing pauses for
    /// [`TYPING_TIMEOUT`]. Selection replacement, pastes, or moving the cursor start a new step.
    pub fn record_insert(&mut self, before: Snapshot, inserted: &str) {
        self.record_insert_at(before, inserted, Instant::now());
    }

    fn record_insert_at(&mut self, before: Snapshot, inserted: &str, now: Instant) {
        let typed = inserted.chars().count() == 1 && before.selection.is_empty();
        let cursor = before.selection.end;
        let continues = self.typing_end.is_some_and(|(end, at)| {
            end == cursor && now.saturating_duration_since(at) <= TYPING_TIMEOUT
        });
        if typed && continues {
            self.typing_end = Some((cursor + inserted.len(), now));
            self.redo.clear();
            return;
        }
        self.record(before);
        if typed {
            self.typing_end = Some((cursor + inserted.len(), now));
        }
    }

    /// The snapshot to restore, given the `current` state; `None` when there is nothing to undo.
    pub fn undo(&mut self, current: Snapshot) -> Option<Snapshot> {
        self.typing_end = None;
        let previous = self.undo.pop()?;
        self.redo.push(current);
        Some(previous)
    }

    /// The snapshot to restore, given the `current` state; `None` when there is nothing to redo.
    pub fn redo(&mut self, current: Snapshot) -> Option<Snapshot> {
        self.typing_end = None;
        let next = self.redo.pop()?;
        self.undo.push(current);
        Some(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(content: &str) -> Snapshot {
        Snapshot {
            content: content.to_string(),
            selection: content.len()..content.len(),
            reversed: false,
        }
    }

    #[test]
    fn undo_restores_previous_and_redo_reapplies() {
        let mut history = History::default();
        history.record(snap("a"));
        assert_eq!(history.undo(snap("ab")), Some(snap("a")));
        assert_eq!(history.redo(snap("a")), Some(snap("ab")));
    }

    /// Types `chars` one at a time, `gap` apart, starting at `start_time`.
    fn type_chars(
        history: &mut History,
        start: &str,
        chars: &str,
        start_time: Instant,
        gap: Duration,
    ) -> (String, Instant) {
        let mut text = start.to_string();
        let mut now = start_time;
        for c in chars.chars() {
            history.record_insert_at(snap(&text), &c.to_string(), now);
            text.push(c);
            now += gap;
        }
        (text, now)
    }

    const FAST: Duration = Duration::from_millis(100);

    #[test]
    fn consecutive_typing_is_one_step() {
        let mut history = History::default();
        let (text, _) = type_chars(&mut history, "", "hi yo", Instant::now(), FAST);
        assert_eq!(history.undo(snap(&text)), Some(snap("")));
        assert_eq!(history.undo(snap("")), None);
    }

    #[test]
    fn pause_longer_than_timeout_starts_a_new_step() {
        let mut history = History::default();
        let t0 = Instant::now();
        let (text, now) = type_chars(&mut history, "", "ab", t0, FAST);
        let later = now + TYPING_TIMEOUT + FAST;
        let (text, _) = type_chars(&mut history, &text, "cd", later, FAST);
        assert_eq!(history.undo(snap(&text)), Some(snap("ab")));
        assert_eq!(history.undo(snap("ab")), Some(snap("")));
    }

    #[test]
    fn timeout_is_measured_from_the_last_keystroke() {
        let mut history = History::default();
        let (text, _) = type_chars(
            &mut history,
            "",
            "abcdefghijklmnop",
            Instant::now(),
            FAST * 5,
        );
        assert_eq!(history.undo(snap(&text)), Some(snap("")));
    }

    #[test]
    fn moving_the_cursor_breaks_typing() {
        let mut history = History::default();
        let t0 = Instant::now();
        let (text, now) = type_chars(&mut history, "", "ab", t0, FAST);
        let moved = Snapshot {
            selection: 0..0,
            ..snap(&text)
        };
        history.record_insert_at(moved, "c", now);
        assert_eq!(
            history.undo(snap("cab")).map(|s| s.content),
            Some("ab".into())
        );
    }

    #[test]
    fn undo_breaks_typing() {
        let mut history = History::default();
        let t0 = Instant::now();
        let (text, now) = type_chars(&mut history, "", "ab", t0, FAST);
        history.undo(snap(&text));
        let (text, _) = type_chars(&mut history, "", "c", now, FAST);
        assert_eq!(history.undo(snap(&text)), Some(snap("")));
    }

    #[test]
    fn empty_history_is_a_no_op() {
        let mut history = History::default();
        assert_eq!(history.undo(snap("a")), None);
        assert_eq!(history.redo(snap("a")), None);
    }

    #[test]
    fn recording_clears_redo() {
        let mut history = History::default();
        history.record(snap("a"));
        history.undo(snap("ab"));
        history.record(snap("a"));
        assert_eq!(history.redo(snap("ac")), None);
    }

    #[test]
    fn caps_the_number_of_entries() {
        let mut history = History::default();
        for i in 0..MAX_ENTRIES + 10 {
            history.record(snap(&i.to_string()));
        }
        let mut steps = 0;
        while history.undo(snap("x")).is_some() {
            steps += 1;
        }
        assert_eq!(steps, MAX_ENTRIES);
    }
}
