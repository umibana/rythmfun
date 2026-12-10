use serde::Deserialize;

#[derive(Debug, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum InputCommand {
    Move { dx: i32, dy: i32 },
    Scroll { dy: i32 },
    Click { button: String },
    Key { key: String },
    Text { text: String },
}

pub fn decode(text: &str) -> Result<InputCommand, String> {
    if text.len() > 4096 { return Err("Mensaje demasiado grande".into()); }
    let command: InputCommand = serde_json::from_str(text).map_err(|_| "Entrada no válida")?;
    let valid = match &command {
        InputCommand::Move { dx, dy } => dx.unsigned_abs() <= 2000 && dy.unsigned_abs() <= 2000,
        InputCommand::Scroll { dy } => dy.unsigned_abs() <= 1200,
        InputCommand::Click { button } => matches!(button.as_str(), "left" | "right"),
        InputCommand::Key { key } => key_code(key).is_some(),
        InputCommand::Text { text } => !text.is_empty() && text.encode_utf16().count() <= 512 && !text.chars().any(char::is_control),
    };
    if valid { Ok(command) } else { Err("Entrada fuera de rango o no admitida".into()) }
}

fn key_code(key: &str) -> Option<u16> {
    Some(match key {
        "Enter" => 0x0d, "Escape" => 0x1b, "Backspace" => 0x08,
        "Tab" => 0x09, "Space" => 0x20, "ArrowLeft" => 0x25,
        "ArrowUp" => 0x26, "ArrowRight" => 0x27, "ArrowDown" => 0x28,
        _ => return None,
    })
}

#[cfg(any(windows, test))]
struct ButtonRelease<F: FnMut(bool) -> Result<(), String>> {
    inject: F,
    released: bool,
}

#[cfg(any(windows, test))]
impl<F: FnMut(bool) -> Result<(), String>> Drop for ButtonRelease<F> {
    fn drop(&mut self) {
        if !self.released { let _ = (self.inject)(false); }
    }
}

#[cfg(any(windows, test))]
fn click_pulse(
    inject: impl FnMut(bool) -> Result<(), String>,
    mut wait: impl FnMut(std::time::Duration),
) -> Result<(), String> {
    let mut button = ButtonRelease { inject, released: false };
    (button.inject)(true)?;
    // SDVX polls the current button state each frame. A down/up in one batch
    // disappears between polls. Include a released interval for adjacent clicks.
    wait(std::time::Duration::from_millis(80));
    (button.inject)(false)?;
    button.released = true;
    wait(std::time::Duration::from_millis(40));
    Ok(())
}

#[cfg(windows)]
pub fn send(command: InputCommand) -> Result<(), String> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
    const INPUT_ERROR: &str = "Windows no aceptó la entrada. Comprueba que el launcher se ejecute con los mismos permisos que el juego.";
    fn mouse(flags: u32, dx: i32, dy: i32, data: u32) -> INPUT {
        INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx, dy, mouseData: data, dwFlags: flags, time: 0, dwExtraInfo: 0 } } }
    }
    fn keyboard(vk: u16, scan: u16, flags: u32) -> INPUT {
        INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: 0 } } }
    }
    let inputs: Vec<INPUT> = match command {
        InputCommand::Move { dx, dy } => vec![mouse(MOUSEEVENTF_MOVE, dx, dy, 0)],
        InputCommand::Scroll { dy } => vec![mouse(MOUSEEVENTF_WHEEL, 0, 0, dy as u32)],
        InputCommand::Click { button } => {
            let (down, up) = if button == "left" { (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP) } else { (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP) };
            // Complete the pulse synchronously before acknowledging it. A socket
            // disconnect cannot cancel the operation while the button is down.
            return click_pulse(|pressed| {
                let input = mouse(if pressed { down } else { up },0,0,0);
                let sent = unsafe { SendInput(1,&input,std::mem::size_of::<INPUT>() as i32) };
                if sent == 1 { Ok(()) } else { Err(INPUT_ERROR.into()) }
            }, std::thread::sleep);
        }
        InputCommand::Key { key } => {
            let vk = key_code(&key).ok_or("Tecla no admitida")?;
            let scan = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) } as u16;
            let flags = KEYEVENTF_SCANCODE | if key.starts_with("Arrow") { KEYEVENTF_EXTENDEDKEY } else { 0 };
            vec![keyboard(0,scan,flags), keyboard(0,scan,flags|KEYEVENTF_KEYUP)]
        }
        InputCommand::Text { text } => text.encode_utf16().flat_map(|unit| [keyboard(0,unit,KEYEVENTF_UNICODE),keyboard(0,unit,KEYEVENTF_UNICODE|KEYEVENTF_KEYUP)]).collect(),
    };
    let sent = unsafe { SendInput(inputs.len() as u32, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32) };
    if sent != inputs.len() as u32 {
        // Best effort release if Windows accepted only part of a down/up pair.
        let releases: Vec<_> = match inputs.first().map(|v| v.r#type) {
            Some(INPUT_KEYBOARD) => inputs.iter().skip(1).step_by(2).copied().collect(),
            Some(INPUT_MOUSE) if inputs.len() == 2 => vec![inputs[1]],
            _ => Vec::new(),
        };
        if !releases.is_empty() { unsafe { SendInput(releases.len() as u32, releases.as_ptr(), std::mem::size_of::<INPUT>() as i32); } }
        return Err(INPUT_ERROR.into());
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn send(_command: InputCommand) -> Result<(), String> {
    Err("El control requiere Windows".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_polled_mouse_observes_each_click_press_and_release() {
        use std::cell::{Cell, RefCell};
        let time = Cell::new(0u64);
        let edges = RefCell::new(Vec::new());
        for _ in 0..2 {
            click_pulse(|down| { edges.borrow_mut().push((time.get(), down)); Ok(()) },
                |delay| time.set(time.get() + delay.as_millis() as u64)).unwrap();
        }
        // Model a game's current-state polling at 30, 60 and 120 fps, including
        // every possible frame offset. A down/up inside one frame is invisible.
        for frame_ms in [33, 16, 8] {
            for phase in 0..frame_ms {
                let (mut previous, mut presses, mut releases) = (false, 0, 0);
                for sample in (phase..=time.get()+frame_ms).step_by(frame_ms as usize) {
                    let down = edges.borrow().iter().rev().find(|(at,_)| *at <= sample).map(|(_,down)| *down).unwrap_or(false);
                    if down && !previous { presses += 1; }
                    if !down && previous { releases += 1; }
                    previous = down;
                }
                assert_eq!((presses,releases),(2,2),"poll interval {frame_ms} ms, phase {phase} ms");
            }
        }
    }

    #[test]
    fn failed_press_still_releases_the_mouse_button() {
        let mut held = false;
        let result = click_pulse(|down| {
            held = down;
            if down { Err("press failed".into()) } else { Ok(()) }
        }, |_| {});
        assert!(result.is_err());
        assert!(!held,"a failed click must never leave a held mouse button");
    }

    #[test]
    fn failed_release_is_retried_and_the_error_is_reported() {
        let (mut held, mut release_failed) = (false, false);
        let result = click_pulse(|down| {
            if !down && !release_failed { release_failed = true; return Err("release failed".into()); }
            held = down; Ok(())
        }, |_| {});
        assert!(result.is_err());
        assert!(!held,"the release guard must retry after an injection error");
    }

    #[test]
    fn accepts_relative_motion_and_unicode_text() {
        assert_eq!(decode(r#"{"type":"move","dx":-21,"dy":8}"#).unwrap(), InputCommand::Move { dx: -21, dy: 8 });
        assert_eq!(decode(r#"{"type":"text","text":"José 🎵"}"#).unwrap(), InputCommand::Text { text: "José 🎵".into() });
        assert!(decode(r#"{"type":"key","key":"Enter"}"#).is_ok());
    }

    #[test]
    fn rejects_unbounded_or_unsupported_input() {
        for message in [
            r#"{"type":"move","dx":100000,"dy":0}"#,
            r#"{"type":"move","dx":1.5,"dy":0}"#,
            r#"{"type":"scroll","dy":2147483647}"#,
            r#"{"type":"click","button":"middle"}"#,
            r#"{"type":"key","key":"Win"}"#,
            r#"{"type":"key","key":"Enter","extra":1}"#,
            r#"{"type":"text","text":"line\nnext"}"#,
            "not json",
        ] { assert!(decode(message).is_err(), "{message}"); }
        let huge = serde_json::json!({"type":"text", "text":"a".repeat(513)}).to_string();
        assert!(decode(&huge).is_err());
    }
}
