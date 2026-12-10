//! IO4 wire layout, including report ID. Ring switches are active-low.
/// One launcher button per action: left, right, back, confirm (zero-based ring indices).
pub const NAVIGATION_BUTTONS: [usize; 4] = [7, 0, 4, 3];
pub fn ring_buttons(report: &[u8]) -> Option<[bool; 8]> {
    if !matches!(report.len(), 32 | 64) || report[0] != 1 { return None; }
    Some([(29, 4), (29, 8), (29, 1), (30, 128),
          (30, 64), (30, 32), (30, 16), (30, 8)]
        .map(|(byte, mask)| report[byte] & mask == 0))
}
