//! Track at most one normal field. Never retain sensitive or unvalidated input.
#[derive(Default)]
pub struct Field {
    pub serial: u32,
    pub epoch: u32,
    pub active: bool,
    next_epoch: u32,
    next_active: bool,
    hint: u32,
    purpose: u32,
    cause: u32,
    pub cursor: u32,
    anchor: u32,
    pending: Option<String>,
    previous: Option<(String, u32)>,
}
impl Field {
    fn clear(&mut self) {
        self.pending = None;
        self.previous = None;
        self.cursor = 0;
        self.anchor = 0;
    }
    fn permitted(&self) -> bool {
        self.hint & 0xc0 == 0 && matches!(self.purpose, 0 | 1 | 7)
    }
    pub fn activate(&mut self) {
        self.clear();
        self.hint = 0;
        self.purpose = 0;
        self.cause = 0;
        self.next_active = true;
        self.next_epoch = self.next_epoch.wrapping_add(1);
    }
    pub fn deactivate(&mut self) {
        self.next_active = false;
        self.clear();
    }
    pub fn content(&mut self, hint: u32, purpose: u32) {
        self.hint = hint;
        self.purpose = purpose;
        if !self.permitted() {
            self.clear();
        }
    }
    pub fn cause(&mut self, cause: u32) {
        self.cause = cause;
    }
    pub fn surrounding(&mut self, text: &[u8], cursor: u32, anchor: u32) {
        if !self.next_active || !self.permitted() || text.len() > 4096 {
            self.clear();
            return;
        }
        let Ok(s) = std::str::from_utf8(text) else {
            self.clear();
            return;
        };
        if !s.is_char_boundary(cursor as usize) || !s.is_char_boundary(anchor as usize) {
            self.clear();
            return;
        }
        self.pending = Some(s.into());
        self.cursor = cursor;
        self.anchor = anchor;
    }
    fn separator(&self, next: &str) -> bool {
        let Some((old, prev)) = &self.previous else {
            return false;
        };
        let index = *prev as usize;
        self.cursor == self.anchor
            && self.cursor == prev + 1
            && next.len() == old.len() + 1
            && next.as_bytes()[..index] == old.as_bytes()[..index]
            && next.as_bytes()[index + 1..] == old.as_bytes()[index..]
            && matches!(next.as_bytes()[index], b' ' | b'\t' | b'\n')
    }
    pub fn done(&mut self, visible: bool) -> (bool, Option<String>) {
        let reset = self.active != self.next_active || self.epoch != self.next_epoch;
        self.serial = self.serial.wrapping_add(1);
        self.active = self.next_active;
        self.epoch = self.next_epoch;
        if !self.active || !self.permitted() {
            self.clear();
            return (reset, None);
        }
        let external = std::mem::take(&mut self.cause) == 0;
        let Some(next) = self.pending.take() else {
            return (reset, None);
        };
        let replacement =
            (!reset && !visible && external && self.separator(&next)).then(|| next.clone());
        self.previous = Some((next, self.cursor));
        (reset, replacement)
    }
    pub fn replace_allowed(&self, before: u32, serial: u32) -> bool {
        self.active && self.permitted() && serial == self.serial && before <= self.cursor
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn active() -> Field {
        let mut field = Field::default();
        field.activate();
        field.surrounding("caféz".as_bytes(), 5, 5);
        assert_eq!(field.done(false), (true, None));
        field
    }
    #[test]
    fn only_one_new_separator_triggers_an_offer() {
        for sep in [" ", "\t", "\n"] {
            let mut field = active();
            let text = format!("café{sep}z");
            field.surrounding(text.as_bytes(), 6, 6);
            assert_eq!(field.done(false), (false, Some(text)));
            assert!(field.replace_allowed(6, 2));
            assert!(!field.replace_allowed(7, 2));
            assert!(!field.replace_allowed(6, 1));
            assert_eq!(field.done(false), (false, None));
        }
    }
    #[test]
    fn reject_pastes_selections_viewer_edits_and_self_generated_events() {
        for (text, cursor, anchor, visible, cause) in [
            ("café  z", 7, 7, false, 0),
            ("café z", 6, 5, false, 0),
            ("café.z", 6, 6, false, 0),
            ("café z", 6, 6, true, 0),
            ("café z", 6, 6, false, 1),
            ("café w", 6, 6, false, 0),
        ] {
            let mut field = active();
            field.cause(cause);
            field.surrounding(text.as_bytes(), cursor, anchor);
            assert_eq!(field.done(visible), (false, None));
        }
    }
    #[test]
    fn sensitive_purposes_and_hints_never_retain_text() {
        for (hint, purpose) in [(64, 0), (128, 1), (0, 8), (0, 9), (0, 2)] {
            let mut field = active();
            field.content(hint, purpose);
            field.surrounding(b"private", 7, 7);
            assert!(field.previous.is_none() && field.pending.is_none());
            assert_eq!(field.done(false), (false, None));
            assert!(!field.replace_allowed(1, field.serial));
        }
    }
    #[test]
    fn invalid_boundaries_and_oversized_inputs_forget_the_previous_snapshot() {
        for (text, cursor) in [("é".as_bytes(), 1), (&[255], 1), (&[0; 4097], 0), (b"x", 2)] {
            let mut field = active();
            field.surrounding(text, cursor, 0);
            assert!(field.previous.is_none() && field.pending.is_none());
        }
    }
    #[test]
    fn deactivation_and_epoch_change_clear_snapshots() {
        let mut field = active();
        field.deactivate();
        assert!(field.previous.is_none());
        assert_eq!(field.done(false), (true, None));
        assert!(!field.active);
        field.activate();
        field.surrounding("café z".as_bytes(), 6, 6);
        assert_eq!(field.done(false), (true, None));
        assert_eq!(field.epoch, 2);
    }
}
