//! Supernova slider protocol, independent of Windows transport.
pub fn frame(command: u8, data: &[u8]) -> Vec<u8> {
    assert!(data.len() <= 255);
    let mut out = vec![0xff];
    let mut sum = 0xffu8;
    for byte in [command, data.len() as u8].into_iter().chain(data.iter().copied()) {
        sum = sum.wrapping_add(byte);
        escaped(&mut out, byte);
    }
    escaped(&mut out, sum.wrapping_neg());
    out
}
fn escaped(out: &mut Vec<u8>, byte: u8) {
    if matches!(byte, 0xfd | 0xff) { out.extend([0xfd, byte - 1]); }
    else { out.push(byte); }
}
#[derive(Default)]
pub struct Decoder { body: Vec<u8>, active: bool, escaped: bool }
impl Decoder {
    pub fn feed(&mut self, bytes: &[u8]) -> Option<Vec<u8>> {
        let mut latest = None;
        for &raw in bytes {
            if raw == 0xff {
                self.body.clear(); self.active = true; self.escaped = false; continue;
            }
            if !self.active { continue; }
            let byte = if self.escaped {
                self.escaped = false;
                if !matches!(raw, 0xfc | 0xfe) { self.active = false; continue; }
                raw + 1
            } else if raw == 0xfd { self.escaped = true; continue; } else { raw };
            self.body.push(byte);
            if self.body.len() >= 2 && self.body.len() == self.body[1] as usize + 3 {
                let sum = self.body.iter().fold(0xffu8, |s, b| s.wrapping_add(*b));
                if sum == 0 && self.body[0] == 1 && self.body[1] == 32 {
                    let mut dbt = Vec::from(b"DBT\0".as_slice());
                    // The serial slider already counts from the physical right,
                    // which is the order tasoller_zones expects. Reversing here
                    // mirrors all four launcher actions relative to its LEDs.
                    dbt.extend_from_slice(&self.body[2..34]);
                    latest = Some(dbt);
                }
                self.active = false;
            }
        }
        latest
    }
}
pub fn fn_buttons(report: &[u8]) -> Option<u8> {
    if report.len() != 64 || report[0] != 1 { return None; }
    // FN1 uses the otherwise unwired 1P bit 7 for skip, so the game
    // does not receive TEST. Accept the factory TEST mapping as well.
    Some((if report[29] & 0x80 != 0 || report[30] & 2 != 0 { 0x80 } else { 0 }) |
         (if report[29] & 0x40 != 0 { 0x40 } else { 0 }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn commands_escape_reserved_bytes_and_checksum() {
        assert_eq!(frame(3, &[]), [0xff, 3, 0, 0xfe]);
        assert_eq!(frame(2, &[0xff, 0xfd]), [0xff, 2, 2, 0xfd, 0xfe, 0xfd, 0xfc, 1]);
    }
    #[test]
    fn streamed_pressures_keep_the_sliders_right_to_left_order() {
        let mut decoder = Decoder::default();
        let mut wire = vec![0xff, 1, 32];
        wire.extend(0..32);
        wire.push(0xf0); // -(0xff + 1 + 32 + sum(0..32)) modulo 256
        assert!(decoder.feed(&wire[..13]).is_none());
        let packet = decoder.feed(&wire[13..]).unwrap();
        assert_eq!(&packet[..4], b"DBT\0");
        assert_eq!(&packet[4..8], &[0,1,2,3]);
        assert_eq!(&packet[32..], &[28,29,30,31]);
    }
    #[test]
    fn physical_quarters_match_the_launchers_left_right_menu_confirm_hints() {
        use crate::controller_profile::{tasoller_zones, Action, ZoneEdges};
        // Slider reports count from the right: confirm, menu, next, previous.
        // Regression: reversing these bytes made confirm move left and menu move right.
        for (start, expected) in [(0,Action::Confirm),(8,Action::Back),(16,Action::Right),(24,Action::Left)] {
            for sensor in start..start+8 {
                let mut decoder = Decoder::default();
                let mut edges = ZoneEdges::default();
                let neutral = decoder.feed(&frame(1, &[0;32])).unwrap();
                assert_eq!(edges.update(tasoller_zones(&neutral).unwrap()), None);
                let mut pressures = [0;32]; pressures[sensor] = 40;
                let touched = decoder.feed(&frame(1, &pressures)).unwrap();
                assert_eq!(edges.update(tasoller_zones(&touched).unwrap()), Some(expected), "serial sensor {sensor}");
            }
        }
    }
    #[test]
    fn corrupt_frames_are_ignored_and_last_complete_frame_wins() {
        let mut decoder = Decoder::default();
        assert!(decoder.feed(&[0xff, 1, 32, 0, 0xff, 4, 0, 0xfd, 0xfc]).is_none());
        let mut wire = vec![0xff,1,32]; wire.extend([0;32]); wire.push(0xe0);
        let mut second = vec![0xff,1,32]; second.extend([20;32]); second.push(0x60);
        wire.extend(second);
        assert_eq!(decoder.feed(&wire).unwrap()[4..], [20;32]);
    }
    #[test]
    fn io4_default_test_service_match_existing_fn_combo_bits() {
        let mut report = [0;64]; report[0] = 1;
        assert_eq!(fn_buttons(&report), Some(0));
        report[30]=2; assert_eq!(fn_buttons(&report), Some(0x80));
        report[29]=0x40; assert_eq!(fn_buttons(&report), Some(0xc0));
        report[30]=0; assert_eq!(fn_buttons(&report), Some(0x40));
        report[0]=0; assert_eq!(fn_buttons(&report), None);
        assert_eq!(fn_buttons(&[1;32]), None);
    }
    #[test]
    fn unwired_skip_signal_does_not_require_test_and_preserves_fn_chord() {
        use crate::controller_profile::{Fn1Tap, StopCombo};
        let mut report = [0;64]; report[0] = 1;
        let mut skip = Fn1Tap::default(); let mut stop = StopCombo::default();
        assert!(!skip.update(fn_buttons(&report).unwrap()));
        assert!(!stop.update(fn_buttons(&report).unwrap()));
        report[29] = 0x80; // 1P bit 7: explicitly unwired in the Toolkit
        assert_eq!(fn_buttons(&report), Some(0x80));
        assert_eq!(report[30] & 2, 0, "skip must not send TEST to the game");
        assert!(!skip.update(fn_buttons(&report).unwrap()));
        report[29] = 0; assert!(skip.update(fn_buttons(&report).unwrap()));
        report[29] = 0xc0; // skip + SERVICE
        assert!(stop.update(fn_buttons(&report).unwrap()));
    }
}
