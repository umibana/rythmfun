//! NoronDX IO4 input reports, including the HID report ID.
//! Wire layout reference: MajdataPlay GeneralHIDDevice (ring switches active-low).
use crate::controller_profile::{Action, ZoneEdges};

pub use crate::io4_report::ring_buttons;

pub fn navigation_zones(buttons: [bool; 8]) -> [bool; 4] {
    crate::io4_report::NAVIGATION_BUTTONS.map(|i| buttons[i])
}

#[derive(Default)]
pub struct Navigation { edges: ZoneEdges }

impl Navigation {
    pub fn update(&mut self, report: &[u8]) -> Option<Action> {
        let Some(buttons) = ring_buttons(report) else {
            self.edges = ZoneEdges::default();
            return None;
        };
        self.edges.update(navigation_zones(buttons))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn idle() -> [u8; 32] {
        let mut report = [0; 32];
        report[0] = 1;
        report[29] = 0x0d;
        report[30] = 0xf8;
        report
    }

    #[test]
    fn decodes_every_active_low_ring_switch_without_auxiliary_bits() {
        let idle = idle();
        assert_eq!(ring_buttons(&idle), Some([false; 8]));
        for (index, (byte, mask)) in [(29,4), (29,8), (29,1), (30,128),
                                     (30,64), (30,32), (30,16), (30,8)].into_iter().enumerate() {
            let mut report = idle;
            report[byte] &= !mask;
            let mut expected = [false; 8];
            expected[index] = true;
            assert_eq!(ring_buttons(&report), Some(expected), "button {}", index + 1);
        }
        let mut auxiliary = idle;
        auxiliary[26] = 1;
        auxiliary[29] |= 0x42;
        auxiliary[30] |= 2;
        assert_eq!(ring_buttons(&auxiliary), Some([false; 8]));
    }

    #[test]
    fn rejects_truncated_wrong_id_and_unsupported_report_sizes() {
        for len in [0, 1, 29, 31, 33, 65] {
            assert_eq!(ring_buttons(&vec![1; len]), None);
        }
        let mut report = idle();
        report[0] = 0;
        assert_eq!(ring_buttons(&report), None);
        let mut full = [0; 64];
        full[..32].copy_from_slice(&idle());
        assert_eq!(ring_buttons(&full), Some([false; 8]));
    }

    #[test]
    fn needs_neutral_ignores_holds_and_rearms_after_invalid_input() {
        let mut nav = Navigation::default();
        let mut confirm = idle();
        confirm[30] &= !128;
        assert_eq!(nav.update(&confirm), None);
        assert_eq!(nav.update(&idle()), None);
        assert_eq!(nav.update(&confirm), Some(Action::Confirm));
        assert_eq!(nav.update(&confirm), None);
        assert_eq!(nav.update(&[]), None);
        assert_eq!(nav.update(&confirm), None);
        nav.update(&idle());
        assert_eq!(nav.update(&confirm), Some(Action::Confirm));
    }

    #[test]
    fn only_four_buttons_navigate_and_duplicate_positions_are_inactive() {
        let mut nav = Navigation::default();
        for (byte, mask, expected) in [(29,4,Action::Right), (30,128,Action::Confirm), (30,64,Action::Back), (30,8,Action::Left)] {
            nav.update(&idle());
            let mut report = idle();
            report[byte] &= !mask;
            assert_eq!(nav.update(&report), Some(expected));
            assert_eq!(nav.update(&report), None, "held buttons must not repeat");
        }
        for (byte, mask) in [(29,8), (29,1), (30,32), (30,16)] {
            nav.update(&idle());
            let mut report = idle(); report[byte] &= !mask;
            assert_eq!(nav.update(&report), None, "unassigned buttons must not navigate or control music");
        }
        nav.update(&idle());
        let mut conflict = idle();
        conflict[29] &= !4;
        conflict[30] &= !8;
        assert_eq!(nav.update(&conflict), None);
        conflict[30] |= 8;
        assert_eq!(nav.update(&conflict), None);
    }
}
