//! A text field that someone types in while others may change the same text on the board.

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Draft {
    /// The board's text that the typing started from.
    base: String,
    /// What was sent and isn't on the board yet.
    sent: Option<String>,
    /// What someone else wrote while there was unsaved typing.
    pub theirs: Option<String>,
}

impl Draft {
    pub fn new(saved: &str) -> Draft {
        Draft {
            base: saved.to_string(),
            sent: None,
            theirs: None,
        }
    }

    /// Takes the board's text. Gives the text to show, if the field should change.
    pub fn board_has(&mut self, saved: &str, typed: &str) -> Option<String> {
        if self.sent.as_deref() == Some(saved) {
            self.sent = None;
            self.base = saved.to_string();
            return None;
        }
        if saved == self.base {
            return None;
        }
        if typed == saved || typed == self.base {
            *self = Draft::new(saved);
            return (typed != saved).then(|| saved.to_string());
        }
        self.theirs = Some(saved.to_string());
        None
    }

    /// The text to save, if any. While there are two versions, nothing is until one is chosen.
    pub fn take_unsaved(&mut self, typed: &str) -> Option<String> {
        if self.theirs.is_some() || typed == self.sent.as_deref().unwrap_or(&self.base) {
            return None;
        }
        self.sent = Some(typed.to_string());
        self.sent.clone()
    }

    /// The board refused what was sent, so it is unsaved again.
    pub fn refused(&mut self) {
        self.sent = None;
    }

    pub fn keep_mine(&mut self) {
        if let Some(theirs) = self.theirs.take() {
            self.base = theirs;
            self.sent = None;
        }
    }

    /// Gives the text to show.
    pub fn use_theirs(&mut self) -> Option<String> {
        let theirs = self.theirs.take()?;
        *self = Draft::new(&theirs);
        Some(theirs)
    }
}

#[cfg(test)]
mod tests {
    use super::Draft;
    use core::prelude::v1::test;

    #[test]
    fn untouched_text_follows_the_board() {
        let mut draft = Draft::new("a");
        assert_eq!(draft.board_has("b", "a"), Some("b".to_string()));
        assert_eq!(
            (draft.board_has("b", "b"), draft.take_unsaved("b")),
            (None, None)
        );
    }

    #[test]
    fn typing_on_while_a_save_is_under_way_is_no_conflict() {
        let mut draft = Draft::new("a");
        assert_eq!(draft.take_unsaved("ab"), Some("ab".to_string()));
        assert_eq!(draft.take_unsaved("ab"), None);
        assert_eq!(draft.board_has("a", "abc"), None);
        assert_eq!(draft.board_has("ab", "abc"), None);
        assert_eq!(draft.theirs, None);
        assert_eq!(draft.take_unsaved("abc"), Some("abc".to_string()));
    }

    #[test]
    fn two_versions_wait_for_a_choice() {
        let mut draft = Draft::new("a");
        assert_eq!(draft.board_has("theirs", "mine"), None);
        assert_eq!(draft.take_unsaved("mine"), None);
        let mut kept = draft.clone();
        kept.keep_mine();
        assert_eq!(kept.take_unsaved("mine"), Some("mine".to_string()));
        assert_eq!(draft.use_theirs(), Some("theirs".to_string()));
        assert_eq!(draft.take_unsaved("theirs"), None);
    }

    #[test]
    fn refused_text_can_be_sent_again() {
        let mut draft = Draft::new("a");
        draft.take_unsaved("b");
        draft.refused();
        assert_eq!(draft.take_unsaved("b"), Some("b".to_string()));
    }
}
