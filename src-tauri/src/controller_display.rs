//! Display profiles selected from physical controller identities.
use crate::Display;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile { Ndx, Tasoller }
impl Profile {
    pub fn mode(self) -> Display {
        Display { width: 1920, height: 1080, hz: if self == Self::Ndx { 60 } else { 120 },
            rotation: Some(if self == Self::Ndx { 270 } else { 0 }) }
    }
}
pub fn select(devices: impl IntoIterator<Item = (u16, u16)>) -> Option<Profile> {
    let mut selected = None;
    for id in devices {
        match id {
            (0x0ca3, 0x0021) => return Some(Profile::Ndx),
            (0x0e8f, 0x1231) => selected = Some(Profile::Tasoller),
            _ => {}
        }
    }
    selected
}
pub fn launch_mode(game: Display, profile: Option<Profile>) -> Display {
    if game != Display::default() { game } else { profile.map_or(game, Profile::mode) }
}
#[derive(Default)]
pub struct State {
    seen: Option<(Profile, String)>,
    checked: Option<std::time::Instant>,
    pub active: Option<(Profile, String)>,
    pub error: Option<String>,
}
impl State {
    /// Selection survives validation failure, so games cannot fall back to stale modes.
    pub fn selected(&self) -> Option<(Profile, String)> { self.seen.clone() }
    pub fn sync(&mut self, profile: Option<Profile>, device: &str, apply: impl FnOnce(Profile, &str) -> Result<(), String>) {
        let key = profile.map(|p| (p, device.to_string()));
        // Games and configuration utilities may change the mode without changing
        // controller identity. Reconcile periodically, including transient failures.
        if self.seen == key && (key.is_none() || self.checked.is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(2))) { return; }
        self.checked = Some(std::time::Instant::now());
        self.seen = key.clone();
        self.active = None;
        self.error = None;
        if let Some((profile, device)) = key {
            match apply(profile, &device) {
                Ok(()) => self.active = Some((profile, device)),
                Err(e) => self.error = Some(e),
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Display, target_mode};

    #[test]
    fn connected_profile_recovers_after_a_failed_apply_or_external_mode_change() {
        let mut state = State::default();
        state.sync(Some(Profile::Ndx), "DISPLAY1", |_, _| Err("temporal".into()));
        std::thread::sleep(std::time::Duration::from_millis(2100));
        state.sync(Some(Profile::Ndx), "DISPLAY1", |_, _| Ok(()));
        assert!(state.active.is_some(), "a transient failure must not disable rotation until reconnect");
        std::thread::sleep(std::time::Duration::from_millis(2100));
        let mut reapplied = false;
        state.sync(Some(Profile::Ndx), "DISPLAY1", |_, _| { reapplied = true; Ok(()) });
        assert!(reapplied, "reconcile the actual display even when the controller has not changed");
    }

    #[test]
    fn explicit_game_profile_wins_even_when_the_other_controller_is_connected() {
        let chunithm = Profile::Tasoller.mode();
        assert_eq!(launch_mode(chunithm, Some(Profile::Ndx)), chunithm);
        assert_eq!(launch_mode(Display::default(), Some(Profile::Ndx)), Profile::Ndx.mode());
        assert_eq!(launch_mode(Display::default(), None), Display::default());
    }

    #[test]
    fn profiles_use_full_hd_and_the_requested_refresh_and_orientation() {
        let ndx = Profile::Ndx.mode();
        assert_eq!(ndx, Display { width: 1920, height: 1080, hz: 60, rotation: Some(270) });
        assert_eq!(target_mode((1920, 1080, 0), &ndx), (1080, 1920, 3));
        let tasoller = Profile::Tasoller.mode();
        assert_eq!(tasoller.hz, 120);
        assert_eq!(target_mode((1080, 1920, 3), &tasoller), (1920, 1080, 0));
    }

    #[test]
    fn io4_has_priority_and_unknown_devices_do_not_select_a_profile() {
        assert_eq!(select([(0x0e8f, 0x1231), (0x0ca3, 0x0021)]), Some(Profile::Ndx));
        assert_eq!(select([(0x0e8f, 0x1231)]), Some(Profile::Tasoller));
        assert_eq!(select([(0x0ca3, 0x9999)]), None);
    }

    #[test]
    fn polls_do_not_repeat_changes_but_switches_and_reconnections_do() {
        let mut state = State::default();
        let mut calls = Vec::new();
        for profile in [Some(Profile::Ndx), Some(Profile::Ndx), None, Some(Profile::Ndx), Some(Profile::Tasoller)] {
            state.sync(profile, "DISPLAY2", |p, d| { calls.push((p, d.to_string())); Ok(()) });
        }
        assert_eq!(calls, vec![(Profile::Ndx, "DISPLAY2".into()), (Profile::Ndx, "DISPLAY2".into()), (Profile::Tasoller, "DISPLAY2".into())]);
        assert_eq!(state.active, Some((Profile::Tasoller, "DISPLAY2".into())));
    }

    #[test]
    fn failed_mode_is_reported_without_retrying_every_input_poll() {
        let mut state = State::default();
        state.sync(Some(Profile::Tasoller), "DISPLAY1", |_, _| Err("120 Hz no compatible".into()));
        state.sync(Some(Profile::Tasoller), "DISPLAY1", |_, _| panic!("must not retry every poll"));
        assert!(state.active.is_none());
        assert_eq!(state.selected(), Some((Profile::Tasoller, "DISPLAY1".into())));
        assert_eq!(state.error.as_deref(), Some("120 Hz no compatible"));
        state.sync(Some(Profile::Tasoller), "DISPLAY2", |_, _| Ok(()));
        assert!(state.error.is_none());
        assert_eq!(state.active.unwrap().1, "DISPLAY2");
    }
}
