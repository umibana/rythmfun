//! Shared launcher display preferences; unrelated to a game's resolution/rotation.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NoronDisplay {
    pub enabled: bool,
    pub automatic: bool,
    /// Scale of Majdata's 1042-unit ring within the 1080x1920 SDEZ reference frame.
    pub scale: f64,
    /// Center moves from reference Y=540 (0) to Y=1380 (1), independent of scale.
    pub position: f64,
    pub offset_x: f64,
    pub calibration_guide: bool,
}
impl Default for NoronDisplay {
    fn default() -> Self { Self { enabled: false, automatic: true, scale: 1.0, position: 1.0, offset_x: 0.0, calibration_guide: false } }
}
impl NoronDisplay {
    pub fn normalized(self) -> Self {
        Self {
            enabled: self.enabled,
            automatic: self.automatic,
            scale: if self.scale.is_finite() { self.scale.clamp(0.5, 1.0) } else { 1.0 },
            position: if self.position.is_finite() { self.position.clamp(0.0, 1.0) } else { 1.0 },
            offset_x: if self.offset_x.is_finite() { self.offset_x.clamp(-160.0, 160.0) } else { 0.0 },
            calibration_guide: self.calibration_guide,
        }
    }
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub fn active(self, connected: bool) -> bool { self.enabled || (self.automatic && connected) }

    pub fn geometry(self, width: f64, height: f64) -> [f64; 3] {
        let p = self.normalized();
        let width = if width.is_finite() { width.max(1.0) } else { 1.0 };
        let height = if height.is_finite() { height.max(1.0) } else { 1.0 };
        let unit = (width / 1080.0).min(height / 1920.0);
        let diameter = 1042.0 * unit * p.scale;
        let center_x = width / 2.0 + p.offset_x * unit;
        let center_y = height / 2.0 + (p.position * 840.0 - 420.0) * unit;
        [(center_x - diameter / 2.0).clamp(0.0, width - diameter),
         (center_y - diameter / 2.0).clamp(0.0, height - diameter), diameter]
    }
    pub fn submonitor_geometry(self, width: f64, height: f64) -> [f64; 4] {
        let width = if width.is_finite() { width.max(1.0) } else { 1.0 };
        let height = if height.is_finite() { height.max(1.0) } else { 1.0 };
        let unit = (width / 1080.0).min(height / 1920.0);
        [(width - 1080.0 * unit) / 2.0, (height - 1920.0 * unit) / 2.0, 1080.0 * unit, 450.0 * unit]
    }
    pub fn music_geometry(self, width: f64, height: f64) -> [f64; 4] {
        let [left, top, width, height] = self.submonitor_geometry(width, height);
        // Raise the band above the cabinet lip, which masks the bottom of the screen.
        [left, top + height - width * (80.0 / 1080.0), width, width * (220.0 / 1080.0)]
    }
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub fn style(self, width: f64, height: f64) -> String {
        let [left, top, diameter] = self.geometry(width, height);
        let [sub_left, sub_top, sub_width, sub_height] = self.submonitor_geometry(width, height);
        let [music_left, music_top, music_width, music_height] = self.music_geometry(width, height);
        format!("--ndx-diameter:{diameter}px;--ndx-left:{left}px;--ndx-top:{top}px;--sub-left:{sub_left}px;--sub-top:{sub_top}px;--sub-width:{sub_width}px;--sub-height:{sub_height}px;--music-left:{music_left}px;--music-top:{music_top}px;--music-width:{music_width}px;--music-height:{music_height}px;")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn submonitor_matches_majdatas_top_rectangle_without_changing_the_ring() {
        let p = NoronDisplay::default();
        assert_eq!(p.submonitor_geometry(1080.0, 1920.0), [0.0, 0.0, 1080.0, 450.0]);
        assert_eq!(p.submonitor_geometry(2160.0, 3840.0), [0.0, 0.0, 2160.0, 900.0]);
        assert!(p.geometry(1080.0, 1920.0)[1] > 450.0);
        let calibrated = NoronDisplay { scale: 0.7, offset_x: 100.0, position: 0.8, ..p };
        assert_eq!(calibrated.submonitor_geometry(1080.0, 1920.0), p.submonitor_geometry(1080.0, 1920.0));
    }
    #[test]
    fn submonitor_uses_the_same_reference_frame_in_letterboxed_windows() {
        let p = NoronDisplay::default();
        assert_eq!(p.submonitor_geometry(1280.0, 720.0), [437.5, 0.0, 405.0, 168.75]);
        for (w, h) in [(320.0, 960.0), (1280.0, 400.0), (1.0, 1.0)] {
            let [x, y, sw, sh] = p.submonitor_geometry(w, h);
            assert!(sw > 0.0 && sh > 0.0);
            assert!(x >= 0.0 && y >= 0.0 && x + sw <= w + 0.001 && y + sh <= h + 0.001);
        }
    }
    #[test]
    fn music_band_uses_the_free_rectangle_below_header_without_moving_the_ring() {
        let p = NoronDisplay::default();
        assert_eq!(p.music_geometry(1080.0, 1920.0), [0.0, 370.0, 1080.0, 220.0]);
        assert_eq!(p.music_geometry(2160.0, 3840.0), [0.0, 740.0, 2160.0, 440.0]);
        assert_eq!(p.music_geometry(1280.0, 720.0), [437.5, 138.75, 405.0, 82.5]);
        let [_, top, _, height] = p.music_geometry(1080.0, 1920.0);
        assert!(top + height <= 600.0, "keep playback controls above the physical cabinet lip");
        assert!(p.music_geometry(1080.0, 1920.0)[1] + 220.0 < p.geometry(1080.0, 1920.0)[1]);
    }
    #[test]
    fn legacy_preferences_keep_normal_layout_and_calibration_stays_on_screen() {
        assert_eq!(serde_json::from_str::<NoronDisplay>("{}").unwrap(), NoronDisplay::default());
        for (scale, position, expected) in [
            (2.0, -3.0, (1.0, 0.0)), (0.0, 2.0, (0.5, 1.0)),
            (f64::NAN, f64::INFINITY, (1.0, 1.0)), (0.8, 0.4, (0.8, 0.4)),
        ] {
            let p = NoronDisplay { enabled: true, scale, position, ..Default::default() }.normalized();
            assert_eq!((p.scale, p.position), expected);
            assert!(p.enabled);
            for (w, h) in [(2160.0_f64, 3840.0_f64), (1280.0, 720.0), (600.0, 600.0)] {
                let [left, top, diameter] = p.geometry(w, h);
                assert!(top >= 0.0 && top + diameter <= h + 0.001);
                assert!(left >= 0.0 && left + diameter <= w + 0.001);
            }
        }
    }
    #[test]
    fn sdez_reference_frame_preserves_the_physical_center_when_resizing() {
        let p = NoronDisplay::default();
        assert_eq!(p.geometry(2160.0, 3840.0), [38.0, 1718.0, 2084.0]);
        let small = NoronDisplay { scale: 0.8, ..p }.geometry(2160.0, 3840.0);
        assert!((small[0] + small[2] / 2.0 - 1080.0).abs() < 0.001);
        assert!((small[1] + small[2] / 2.0 - 2760.0).abs() < 0.001);
    }
    #[test]
    fn old_preferences_enable_automatic_cabinet_fitting_but_allow_an_explicit_normal_view() {
        let p: NoronDisplay = serde_json::from_str("{}").unwrap();
        assert!(!p.active(false));
        assert!(p.active(true));
        assert!(!NoronDisplay { automatic: false, enabled: false, ..p }.active(true));
        assert!(NoronDisplay { automatic: false, enabled: true, ..p }.active(false));
    }
    #[test]
    fn horizontal_calibration_and_extreme_window_ratios_keep_the_circle_visible() {
        for (w, h) in [(2160.0,3840.0), (320.0,960.0), (1280.0,400.0), (1.0,1.0)] {
            for offset_x in [-160.0, 0.0, 160.0, f64::NAN] {
                for position in [0.0, 0.5, 1.0] {
                    let p = NoronDisplay { offset_x, position, ..Default::default() };
                    let [x, y, d] = p.geometry(w, h);
                    assert!(x >= 0.0 && y >= 0.0 && x + d <= w + 0.001 && y + d <= h + 0.001);
                }
            }
        }
    }
}
