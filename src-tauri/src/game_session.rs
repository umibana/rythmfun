#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::Ordering;

    #[test]
    fn stop_is_scoped_to_the_current_game() {
        let sessions = Sessions::default();
        assert!(!sessions.request_stop());
        let first = sessions.start();
        assert!(sessions.request_stop());
        assert!(first.stop.load(Ordering::SeqCst));
        drop(first);
        assert!(!sessions.request_stop());
        let second = sessions.start();
        assert!(!second.stop.load(Ordering::SeqCst));
    }
}
use std::sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}};

#[derive(Default)]
pub struct Sessions(Mutex<Option<Arc<AtomicBool>>>);

impl Sessions {
    // The caller holds APP_ACTIVITY for the full session.
    pub fn start(&self) -> Session<'_> {
        let stop = Arc::new(AtomicBool::new(false));
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(stop.clone());
        Session { sessions: self, stop }
    }

    pub fn request_stop(&self) -> bool {
        let current = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(stop) = current.as_ref() {
            stop.store(true, Ordering::SeqCst);
            true
        } else { false }
    }
}

pub struct Session<'a> { sessions: &'a Sessions, pub stop: Arc<AtomicBool> }
impl Drop for Session<'_> {
    fn drop(&mut self) {
        *self.sessions.0.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

pub static GAME_SESSIONS: Sessions = Sessions(Mutex::new(None));

