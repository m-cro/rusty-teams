//! A setting that the app shows before Teams has it.

use tokio::sync::oneshot;

/// The changes of one setting that are on their way. They go out one after the other, and when the
/// last one fails the setting goes back to what Teams has.
pub(crate) struct LocalChange<T> {
    on_their_way: usize,
    saved: Option<T>,
    newest: Option<T>,
    last_turn: Option<oneshot::Receiver<()>>,
}

impl<T> Default for LocalChange<T> {
    fn default() -> Self {
        LocalChange {
            on_their_way: 0,
            saved: None,
            newest: None,
            last_turn: None,
        }
    }
}

/// The place of a change in the line. The next one comes when this is dropped.
pub(crate) struct Turn {
    before: Option<oneshot::Receiver<()>>,
    _after: oneshot::Sender<()>,
}

impl Turn {
    pub(crate) async fn come(&mut self) {
        if let Some(before) = self.before.take() {
            let _ = before.await;
        }
    }
}

impl<T: Clone> LocalChange<T> {
    /// `shown` is what the setting was before this change.
    pub(crate) fn start(&mut self, shown: T, wanted: T) -> Turn {
        if self.on_their_way == 0 {
            self.saved = Some(shown);
        }
        self.on_their_way += 1;
        self.newest = Some(wanted);
        let (after, last_turn) = oneshot::channel();
        Turn {
            before: self.last_turn.replace(last_turn),
            _after: after,
        }
    }

    /// Notes what a change saved, or nothing when it failed. Returns what the setting goes back to.
    pub(crate) fn finish(&mut self, sent: Option<T>) -> Option<T> {
        self.on_their_way = self.on_their_way.saturating_sub(1);
        let failed = sent.is_none();
        if let Some(sent) = sent {
            self.saved = Some(sent);
        }
        if self.on_their_way > 0 {
            return None;
        }
        let saved = std::mem::take(self).saved;
        saved.filter(|_| failed)
    }

    /// Takes what Teams has now. Returns what to show in its place: an answer to an earlier change
    /// does not hide a later one.
    pub(crate) fn read(&mut self, saved: impl FnOnce(Option<&T>) -> T) -> Option<T> {
        if self.on_their_way == 0 {
            return None;
        }
        self.saved = Some(saved(self.saved.as_ref()));
        self.newest.clone().filter(|_| self.on_their_way > 1)
    }
}

#[cfg(test)]
mod tests {
    use super::LocalChange;

    #[test]
    fn only_the_last_failure_goes_back_to_what_was_saved() {
        let mut change = LocalChange::default();
        let _first = change.start("none", "busy");
        let _second = change.start("busy", "away");
        assert_eq!(change.finish(None), None);
        assert_eq!(change.finish(None), Some("none"));

        let _first = change.start("none", "busy");
        let _second = change.start("busy", "away");
        assert_eq!(change.finish(Some("busy")), None);
        assert_eq!(change.finish(None), Some("busy"));

        let _first = change.start("none", "busy");
        let _second = change.start("busy", "away");
        assert_eq!(change.finish(None), None);
        assert_eq!(change.finish(Some("away")), None);
    }

    #[test]
    fn an_earlier_answer_does_not_hide_a_later_change() {
        let mut change = LocalChange::default();
        assert_eq!(change.read(|_| "none"), None);
        let _first = change.start("none", "busy");
        assert_eq!(change.read(|_| "busy"), None);
        let _second = change.start("busy", "away");
        assert_eq!(change.read(|_| "busy"), Some("away"));
    }

    #[tokio::test]
    async fn changes_go_out_in_order() {
        let mut change = LocalChange::default();
        let mut first = change.start(0, 1);
        let mut second = change.start(1, 2);
        first.come().await;
        let waits = tokio::time::timeout(std::time::Duration::from_millis(5), second.come());
        assert!(waits.await.is_err());
    }

    #[tokio::test]
    async fn the_next_change_comes_when_the_one_before_has_ended() {
        let mut change = LocalChange::default();
        let first = change.start(0, 1);
        let mut second = change.start(1, 2);
        drop(first);
        second.come().await;
    }
}
