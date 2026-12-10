pub fn state(identity: &str, buttons: impl Fn(u32) -> bool) -> Option<[bool; 4]> {
    let id = identity.to_ascii_lowercase();
    if !id.contains("1ccf") || !id.contains("101c") { return None; }
    Some([buttons(0) || buttons(2), buttons(3) || buttons(1), buttons(8), false])
}

#[cfg(test)]
mod tests {
    use super::*;
    const DEVICE: &str = "Yuancon (Vendor: 1ccf Product: 101c)";
    #[test]
    fn measured_buttons_navigate_and_confirm() {
        for (button, expected) in [
            (0, [true, false, false, false]),
            (3, [false, true, false, false]),
            (1, [false, true, false, false]),
            (2, [true, false, false, false]),
            (8, [false, false, true, false]),
        ] {
            assert_eq!(state(DEVICE, |i| i == button), Some(expected));
        }
    }
    #[test]
    fn extra_button_and_idle_do_not_navigate() {
        assert_eq!(state(DEVICE, |i| i == 9), Some([false; 4]));
        assert_eq!(state(DEVICE, |_| false), Some([false; 4]));
    }
    #[test]
    fn other_controllers_keep_their_mapping() {
        assert_eq!(state("Xbox 360 Controller", |_| true), None);
        assert_eq!(state("Vendor: 1ccf Product: 0000", |_| true), None);
    }
}
