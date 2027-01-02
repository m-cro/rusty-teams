//! A setting that is saved as a whole, where only the newest value matters.

/// One save at a time. A value chosen meanwhile goes out after it, those in between never do.
#[derive(Debug)]
pub struct NewestSave<T> {
    /// What the service has, while a save is running.
    saved: Option<T>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum AfterSave<T> {
    Done,
    /// Something else was chosen meanwhile.
    SendNewest,
    /// The save failed. This is what the service has.
    GoBack(T),
}

impl<T> Default for NewestSave<T> {
    fn default() -> Self {
        NewestSave { saved: None }
    }
}

impl<T: Clone + PartialEq> NewestSave<T> {
    /// `before` is the value before this choice. Says whether to send it now.
    pub fn start(&mut self, before: T) -> bool {
        let is_first = self.saved.is_none();
        self.saved.get_or_insert(before);
        is_first
    }

    pub fn is_running(&self) -> bool {
        self.saved.is_some()
    }

    /// `newest` is the value that shows now.
    pub fn finish(&mut self, sent: T, worked: bool, newest: &T) -> AfterSave<T> {
        let was_newest = sent == *newest;
        if worked {
            self.saved = Some(sent);
        }
        if self.saved.as_ref() == Some(newest) {
            self.saved = None;
            return AfterSave::Done;
        }
        match self.saved.take_if(|_| was_newest) {
            Some(saved) => AfterSave::GoBack(saved),
            None => AfterSave::SendNewest,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{AfterSave, NewestSave};

    #[test]
    fn only_the_newest_value_goes_out_after_the_running_save() {
        let mut save = NewestSave::default();
        assert!(save.start(1));
        assert!(!save.start(2));
        assert!(!save.start(3));
        assert_eq!(save.finish(2, true, &4), AfterSave::SendNewest);
        assert_eq!(save.finish(4, true, &4), AfterSave::Done);
        assert!(!save.is_running());
    }

    #[test]
    fn a_failure_goes_back_to_what_was_saved_last() {
        let mut save = NewestSave::default();
        save.start(1);
        save.start(2);
        assert_eq!(save.finish(2, true, &3), AfterSave::SendNewest);
        assert_eq!(save.finish(3, false, &3), AfterSave::GoBack(2));
        assert!(save.start(2));
        assert_eq!(save.finish(3, false, &4), AfterSave::SendNewest);
        assert_eq!(save.finish(4, false, &4), AfterSave::GoBack(2));
    }

    #[test]
    fn a_value_chosen_back_is_not_sent_again_after_a_failure() {
        let mut save = NewestSave::default();
        save.start(1);
        save.start(2);
        assert_eq!(save.finish(2, false, &1), AfterSave::Done);
        assert!(!save.is_running());
    }
}
