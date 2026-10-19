//! Keep a second launcher from competing for the game's USB input.
use std::ffi::c_void;

type Handle = *mut c_void;

#[link(name = "kernel32")]
extern "system" {
    fn CreateMutexW(security: Handle, owner: i32, name: *const u16) -> Handle;
    fn GetLastError() -> u32;
    fn CloseHandle(handle: Handle) -> i32;
}

pub struct Instance(Handle);

impl Drop for Instance {
    fn drop(&mut self) { unsafe { CloseHandle(self.0); } }
}

pub fn acquire() -> std::io::Result<Option<Instance>> {
    acquire_named("Local\\RythmFun.Launcher.Instance")
}

fn acquire_named(name: &str) -> std::io::Result<Option<Instance>> {
    let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
    let handle = unsafe { CreateMutexW(std::ptr::null_mut(), 0, name.as_ptr()) };
    let error = unsafe { GetLastError() };
    if handle.is_null() { return Err(std::io::Error::last_os_error()); }
    if error == 183 { // ERROR_ALREADY_EXISTS: close our reference, leave the owner running.
        unsafe { CloseHandle(handle); }
        return Ok(None);
    }
    Ok(Some(Instance(handle)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_launcher_is_refused_until_first_exits() {
        let name = format!("Local\\RythmFun.Instance.Test.{}", std::process::id());
        let first = acquire_named(&name).unwrap().unwrap();
        assert!(acquire_named(&name).unwrap().is_none(), "second launcher must not start its USB reader");
        check_child(&name, "busy");
        drop(first);
        check_child(&name, "free");
        assert!(acquire_named(&name).unwrap().is_some(), "launcher can restart after exit");
    }

    fn check_child(name: &str, expected: &str) {
        let module = module_path!().split_once("::").unwrap().1;
        let test = format!("{module}::other_process");
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", &test, "--nocapture"])
            .env("RYTHMFUN_INSTANCE_TEST_NAME", name)
            .env("RYTHMFUN_INSTANCE_TEST_EXPECTED", expected)
            .status().unwrap();
        assert!(status.success());
    }

    #[test]
    fn other_process() {
        let Ok(name) = std::env::var("RYTHMFUN_INSTANCE_TEST_NAME") else { return; };
        let instance = acquire_named(&name).unwrap();
        assert_eq!(instance.is_some(), std::env::var("RYTHMFUN_INSTANCE_TEST_EXPECTED").unwrap() == "free");
    }
}
