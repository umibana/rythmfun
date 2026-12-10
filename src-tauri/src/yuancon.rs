#[derive(Default)]
pub struct Navigation { previous: Option<u32>, paused: bool }
impl Navigation {
    pub fn update(&mut self, buttons: Option<u32>) -> Vec<&'static str> {
        if self.paused { self.previous = None; return Vec::new(); }
        let previous = self.previous;
        self.previous = buttons;
        let (Some(now), Some(was)) = (buttons, previous) else { return Vec::new(); };
        let pressed = now & !was;
        [(1 | 4, "left"), (8 | 2, "right"), (256, "confirm")]
            .into_iter().filter(|(mask, _)| pressed & mask != 0).map(|(_, action)| action).collect()
    }
    pub fn pause(&mut self) { self.paused = true; self.previous = None; }
    pub fn resume(&mut self) { self.paused = false; self.previous = None; }
}

#[repr(C)]
struct JoyCaps {
    manufacturer: u16, product: u16, name: [u16; 32], values: [u32; 19],
    registry: [u16; 32], oem: [u16; 260],
}
#[repr(C)]
#[derive(Default)]
struct JoyInfo {
    size: u32, flags: u32, x: u32, y: u32, z: u32, r: u32, u: u32, v: u32,
    buttons: u32, button_number: u32, pov: u32, reserved1: u32, reserved2: u32,
}
#[link(name = "winmm")]
extern "system" {
    fn joyGetDevCapsW(id: usize, caps: *mut JoyCaps, size: u32) -> u32;
    fn joyGetPosEx(id: u32, info: *mut JoyInfo) -> u32;
}

/// Uses the same read-only WinMM path as the verified physical button capture.
/// No HID/serial handles, firmware commands, axis mapping or browser permissions.
pub fn read_buttons() -> Option<u32> {
    for id in 0..16 {
        let mut caps: JoyCaps = unsafe { std::mem::zeroed() };
        if unsafe { joyGetDevCapsW(id, &mut caps, std::mem::size_of::<JoyCaps>() as u32) } != 0
            || (caps.manufacturer, caps.product) != (0x1ccf, 0x101c) || caps.values[6] == 0 { continue; }
        let mut info = JoyInfo { size: std::mem::size_of::<JoyInfo>() as u32, flags: 0x80, ..Default::default() };
        if unsafe { joyGetPosEx(id as u32, &mut info) } == 0 { return Some(info.buttons); }
    }
    None
}

impl Navigation {
    pub fn poll(&mut self) -> Option<(u32, Vec<&'static str>)> {
        if self.paused { return None; }
        let buttons = read_buttons();
        let actions = self.update(buttons);
        buttons.map(|buttons| (buttons, actions))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn winmm_structs_match_the_windows_abi() {
        assert_eq!(std::mem::size_of::<JoyCaps>(), 728);
        assert_eq!(std::mem::size_of::<JoyInfo>(), 52);
    }
    #[test]
    fn captured_buttons_generate_one_navigation_action_per_press() {
        let mut nav = Navigation::default();
        assert!(nav.update(Some(0)).is_empty());
        for (mask, action) in [(1,"left"),(8,"right"),(2,"right"),(4,"left"),(256,"confirm")] {
            assert_eq!(nav.update(Some(mask)), vec![action]);
            assert!(nav.update(Some(mask)).is_empty());
            assert!(nav.update(Some(0)).is_empty());
        }
        assert!(nav.update(Some(512)).is_empty());
    }
    #[test]
    fn reconnect_and_resume_do_not_confirm_a_held_start() {
        let mut nav = Navigation::default();
        assert!(nav.update(Some(256)).is_empty());
        nav.update(None);
        assert!(nav.update(Some(256)).is_empty());
        nav.pause();
        assert!(nav.update(Some(1)).is_empty());
        nav.resume();
        assert!(nav.update(Some(256)).is_empty());
        nav.update(Some(0));
        assert_eq!(nav.update(Some(256)), vec!["confirm"]);
    }
}
