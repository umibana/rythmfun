use std::sync::atomic::{AtomicBool, Ordering};

/// Serializes launcher-started gameplay and chart imports, which both need
/// exclusive access to the game installation.
pub struct Activity {
    active: AtomicBool,
}

impl Activity {
    pub const fn new() -> Self {
        Self {
            active: AtomicBool::new(false),
        }
    }

    pub fn try_acquire(&self) -> Option<ActivityGuard<'_>> {
        self.active
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .ok()
            .map(|_| ActivityGuard { activity: self })
    }
}

pub struct ActivityGuard<'a> {
    activity: &'a Activity,
}

impl Drop for ActivityGuard<'_> {
    fn drop(&mut self) {
        self.activity.active.store(false, Ordering::Release);
    }
}

pub static APP_ACTIVITY: Activity = Activity::new();

#[cfg(test)]
mod tests {
    use super::Activity;
    use std::sync::Arc;
    use std::thread;

    #[test]
    fn only_one_game_or_import_can_be_active() {
        let activity = Activity::new();
        let import = activity
            .try_acquire()
            .expect("first operation should start");
        assert!(
            activity.try_acquire().is_none(),
            "game/import overlap must be refused"
        );
        drop(import);
        assert!(
            activity.try_acquire().is_some(),
            "next operation should start after completion"
        );
    }

    #[test]
    fn guard_releases_activity_when_operation_unwinds() {
        let activity = Activity::new();
        let _ = std::panic::catch_unwind(|| {
            let _guard = activity.try_acquire().unwrap();
            panic!("simulate a failed blocking operation");
        });
        assert!(activity.try_acquire().is_some());
    }

    #[test]
    fn guard_releases_activity_after_operation_error() {
        let activity = Activity::new();
        let result: Result<(), &str> = (|| {
            let _guard = activity.try_acquire().unwrap();
            Err("operation failed")
        })();
        assert_eq!(result, Err("operation failed"));
        assert!(activity.try_acquire().is_some());
    }

    #[test]
    fn shared_activity_guard_serializes_threads() {
        let activity = Arc::new(Activity::new());
        let guard = activity.try_acquire().unwrap();
        let other = Arc::clone(&activity);
        let join = thread::spawn(move || other.try_acquire().is_some());
        assert!(
            !join.join().unwrap(),
            "another thread must not acquire during import/game"
        );
        drop(guard);
        assert!(activity.try_acquire().is_some());
    }
}
