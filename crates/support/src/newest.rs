use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

/// The newest thing only. Writing replaces what nobody has read yet.
#[derive(Debug)]
pub struct Newest<T> {
    slot: Mutex<(Option<T>, bool)>,
    changed: Condvar,
}

impl<T> Default for Newest<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Newest<T> {
    /// Holds nothing yet.
    #[must_use]
    pub const fn new() -> Self {
        Self { slot: Mutex::new((None, false)), changed: Condvar::new() }
    }

    fn lock(&self) -> MutexGuard<'_, (Option<T>, bool)> {
        // The slot is replaced in one step, so a crashed writer can't have
        // left half a value behind.
        self.slot.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Puts a value there for the other thread.
    pub fn put(&self, value: T) {
        self.lock().0 = Some(value);
        self.changed.notify_one();
    }

    /// Takes the value, if there is one.
    pub fn take(&self) -> Option<T> {
        self.lock().0.take()
    }

    /// Has the last value been taken?
    pub fn is_empty(&self) -> bool {
        self.lock().0.is_none()
    }

    /// Waits for a value. `None` means the app is closing.
    pub fn wait(&self) -> Option<T> {
        let mut slot = self.lock();
        loop {
            if slot.1 {
                return None;
            }
            if let Some(value) = slot.0.take() {
                return Some(value);
            }
            slot = self.changed.wait(slot).unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Ends all waiting, now and later.
    pub fn close(&self) {
        self.lock().1 = true;
        self.changed.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;

    #[test]
    fn only_the_newest_value_is_kept_and_closing_ends_the_wait() {
        let slot = Arc::new(Newest::new());
        slot.put(1);
        slot.put(2);
        assert_eq!(slot.take(), Some(2));
        assert!(slot.is_empty());
        let waiting = {
            let slot = Arc::clone(&slot);
            thread::spawn(move || (slot.wait(), slot.wait()))
        };
        slot.put(3);
        while !slot.is_empty() {
            thread::yield_now();
        }
        slot.close();
        assert_eq!(waiting.join().unwrap(), (Some(3), None));
    }
}
