use model::{Area, TargetKind};
use std::sync::{Mutex, PoisonError};

/// What is in the app's own window.
///
/// Asking Windows for it would mean that the app waits for itself, so the
/// window tells it here.
#[derive(Debug, Default)]
pub struct OwnWindow(Mutex<Option<Known>>);

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Known {
    /// How Windows calls the window.
    pub(crate) id: usize,
    pub(crate) things: Vec<(Area, TargetKind)>,
}

impl OwnWindow {
    /// The window shows these things, at these places of the desktop.
    pub fn shows(&self, id: usize, things: Vec<(Area, TargetKind)>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(Known { id, things });
    }

    /// The window is closed.
    pub fn is_gone(&self) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    pub(crate) fn known(&self) -> Option<Known> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_knows_the_window_until_that_is_gone() {
        let own = OwnWindow::default();
        assert_eq!(own.known(), None);
        let things = vec![(Area::new(1.0, 2.0, 30.0, 40.0), TargetKind::Click)];
        own.shows(7, things.clone());
        assert_eq!(own.known(), Some(Known { id: 7, things }));
        own.is_gone();
        assert_eq!(own.known(), None);
    }
}
