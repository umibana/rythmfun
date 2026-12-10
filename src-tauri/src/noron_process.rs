//! Release the configuration app's exclusive serial handles before gameplay.

use std::{ffi::c_void, mem::{size_of, zeroed}};
type Handle = *mut c_void;
#[repr(C)]
struct ProcessEntry {
    size: u32, usage: u32, pid: u32, heap: usize, module: u32, threads: u32,
    parent: u32, priority: i32, flags: u32, name: [u16; 260],
}
#[link(name = "kernel32")]
extern "system" {
    fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> Handle;
    fn Process32FirstW(snapshot: Handle, entry: *mut ProcessEntry) -> i32;
    fn Process32NextW(snapshot: Handle, entry: *mut ProcessEntry) -> i32;
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> Handle;
    fn QueryFullProcessImageNameW(process: Handle, flags: u32, name: *mut u16, size: *mut u32) -> i32;
    fn WaitForSingleObject(handle: Handle, milliseconds: u32) -> u32;
    fn TerminateProcess(process: Handle, exit_code: u32) -> i32;
    fn CloseHandle(handle: Handle) -> i32;
    fn GetLastError() -> u32;
}
#[link(name = "user32")]
extern "system" {
    fn EnumWindows(callback: unsafe extern "system" fn(Handle, isize) -> i32, data: isize) -> i32;
    fn GetWindowThreadProcessId(window: Handle, pid: *mut u32) -> u32;
    fn PostMessageW(window: Handle, message: u32, wparam: usize, lparam: isize) -> i32;
}
struct OwnedHandle(Handle);
impl Drop for OwnedHandle {
    fn drop(&mut self) { unsafe { CloseHandle(self.0); } }
}

pub fn required(binding: Option<&str>, ndx_connected: bool) -> bool {
    binding.map_or(ndx_connected, |id| id.eq_ignore_ascii_case("hid:0ca3:0021"))
}

pub fn close_configuration_app() -> Result<(), String> {
    close_named("Noron.exe").map_err(|error| format!("No se pudo cerrar Noron para liberar el touch. Cierra Noron y reintenta: {error}"))
}

unsafe extern "system" fn request_close(window: Handle, target_pid: isize) -> i32 {
    let mut pid = 0;
    GetWindowThreadProcessId(window, &mut pid);
    if pid == target_pid as u32 { PostMessageW(window, 0x0010, 0, 0); } // WM_CLOSE
    1
}

fn close_named(name: &str) -> Result<(), String> {
    let snapshot = unsafe { CreateToolhelp32Snapshot(2, 0) }; // TH32CS_SNAPPROCESS
    if snapshot as isize == -1 { return Err(std::io::Error::last_os_error().to_string()); }
    let snapshot = OwnedHandle(snapshot);
    let mut entry: ProcessEntry = unsafe { zeroed() };
    entry.size = size_of::<ProcessEntry>() as u32;
    let mut found = unsafe { Process32FirstW(snapshot.0, &mut entry) };
    while found != 0 {
        let length = entry.name.iter().position(|c| *c == 0).unwrap_or(entry.name.len());
        if String::from_utf16_lossy(&entry.name[..length]).eq_ignore_ascii_case(name) {
            close_process(entry.pid, name)?;
        }
        found = unsafe { Process32NextW(snapshot.0, &mut entry) };
    }
    if unsafe { GetLastError() } != 18 { return Err(std::io::Error::last_os_error().to_string()); }
    Ok(())
}

fn close_process(pid: u32, expected_name: &str) -> Result<(), String> {
    let process = unsafe { OpenProcess(0x0010_1001, 0, pid) }; // synchronize, query limited, terminate
    if process.is_null() {
        if unsafe { GetLastError() } == 87 { return Ok(()); } // Exited since snapshot.
        return Err(std::io::Error::last_os_error().to_string());
    }
    let process = OwnedHandle(process);
    if unsafe { WaitForSingleObject(process.0, 0) } == 0 { return Ok(()); }
    // Validate the opened process identity in case its PID was reused.
    let mut path = vec![0u16; 32768];
    let mut length = path.len() as u32;
    if unsafe { QueryFullProcessImageNameW(process.0, 0, path.as_mut_ptr(), &mut length) } == 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    let path = String::from_utf16_lossy(&path[..length as usize]);
    if !path.rsplit('\\').next().unwrap_or("").eq_ignore_ascii_case(expected_name) { return Ok(()); }
    unsafe { EnumWindows(request_close, pid as isize); }
    if unsafe { WaitForSingleObject(process.0, 2000) } == 0 { return Ok(()); }
    // A hidden or unresponsive app must also release its exclusive serial handles.
    if unsafe { TerminateProcess(process.0, 0) } == 0 && unsafe { WaitForSingleObject(process.0, 0) } != 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    if unsafe { WaitForSingleObject(process.0, 3000) } != 0 { return Err("Noron sigue en ejecución".into()); }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closes_only_the_named_process_and_waits_for_exit() {
        let directory = std::env::temp_dir().join(format!("rythmfun-close-test-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let name = format!("NoronFixture-{}.exe", std::process::id());
        let executable = directory.join(&name);
        let current = std::env::current_exe().unwrap();
        std::fs::copy(&current, &executable).unwrap();
        std::fs::copy(format!("{}.manifest", current.display()), format!("{}.manifest", executable.display())).unwrap();
        let loader = current.parent().unwrap().join("WebView2Loader.dll");
        if loader.exists() { std::fs::copy(loader, directory.join("WebView2Loader.dll")).unwrap(); }
        let ready = directory.join("ready");
        let _ = std::fs::remove_file(&ready);
        let module = module_path!().split_once("::").unwrap().1;
        let mut child = std::process::Command::new(&executable)
            .args(["--exact", &format!("{module}::waiting_child")])
            .env("RYTHMFUN_CLOSE_TEST_CHILD", &ready).spawn().unwrap();
        let start = std::time::Instant::now();
        while !ready.exists() && start.elapsed().as_secs() < 5 {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        if !ready.exists() { let _ = child.kill(); panic!("Test child failed to start: {:?}", child.wait()); }
        close_named("RythmFun-Nonexistent-Noron.exe").unwrap();
        assert!(child.try_wait().unwrap().is_none(), "unrelated processes must survive");
        let result = close_named(&name);
        if result.is_err() { let _ = child.kill(); }
        result.unwrap();
        assert!(child.try_wait().unwrap().is_some(), "return only after serial handles are released");
        close_named(&name).unwrap(); // Already closed is a success.
    }

    #[test]
    fn waiting_child() {
        if let Some(ready) = std::env::var_os("RYTHMFUN_CLOSE_TEST_CHILD") {
            std::fs::write(ready, "ready").unwrap();
            std::thread::sleep(std::time::Duration::from_secs(60));
        }
    }

    #[test]
    fn closes_for_ndx_games_and_unbound_ndx_but_not_other_associations() {
        assert!(required(Some("hid:0ca3:0021"), false));
        assert!(required(None, true));
        assert!(!required(None, false));
        assert!(!required(Some("hid:0e8f:1231"), true));
    }
}
