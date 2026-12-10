//! Windows-only: Job Object launch/wait, display mode changes, script runner.

use crate::{target_mode, Display};
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::time::Duration;
use std::sync::atomic::{AtomicBool, Ordering};
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HANDLE, ERROR_MORE_DATA, WAIT_OBJECT_0};
use windows_sys::Win32::Graphics::Gdi::{
    ChangeDisplaySettingsExW, EnumDisplaySettingsW, DEVMODEW, DISP_CHANGE_SUCCESSFUL, DM_DISPLAYFREQUENCY,
    DM_DISPLAYORIENTATION, DM_PELSHEIGHT, DM_PELSWIDTH, ENUM_CURRENT_SETTINGS, CDS_TEST,
};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectBasicAccountingInformation, QueryInformationJobObject, TerminateJobObject,
    JOBOBJECT_BASIC_ACCOUNTING_INFORMATION, JOBOBJECT_BASIC_PROCESS_ID_LIST, JobObjectBasicProcessIdList, IsProcessInJob,
};
use windows_sys::Win32::System::Threading::{
    CreateProcessW, ResumeThread, TerminateProcess, CREATE_NO_WINDOW, CREATE_SUSPENDED, PROCESS_INFORMATION, STARTUPINFOW,
    OpenProcess, QueryFullProcessImageNameW, WaitForSingleObject, PROCESS_QUERY_LIMITED_INFORMATION,
};

fn last_error() -> String {
    std::io::Error::last_os_error().to_string()
}

/// The mod owns this event; absent in other games. Never inject keyboard input.
pub fn request_track_skip() {
    #[link(name = "kernel32")]
    extern "system" {
        fn OpenEventW(access: u32, inherit: i32, name: *const u16) -> HANDLE;
        fn SetEvent(event: HANDLE) -> i32;
    }
    let name: Vec<u16> = "Local\\RythmFun.ChuniQOL.TrackSkip".encode_utf16().chain([0]).collect();
    unsafe {
        let event = OpenEventW(2, 0, name.as_ptr());
        if !event.is_null() { SetEvent(event); CloseHandle(event); }
    }
}

fn wide(s: &std::ffi::OsStr) -> Vec<u16> {
    s.encode_wide().chain([0]).collect()
}

fn folder(path: &str) -> Result<&Path, String> {
    Path::new(path).parent().filter(|p| !p.as_os_str().is_empty()).ok_or_else(|| format!("ruta inválida: {path}"))
}

/// Runs a .bat/.cmd/.exe from its folder with no console window and waits for it.
pub fn run_script(path: &str) -> Result<(), String> {
    // ponytail: paths containing `"` break cmd quoting; same limit as the game launch.
    let status = std::process::Command::new("cmd")
        .raw_arg(format!("/S /C \"\"{path}\"\""))
        .current_dir(folder(path)?)
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{path} terminó con código {}", status.code().unwrap_or(-1)))
    }
}

struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

/// Find maimai's actual game process within this session, never by global name.
/// Keep its handle so exit detection cannot confuse a reused PID with the game.
fn find_maimai(job: HANDLE) -> Result<Option<Handle>, String> {
    // usize storage aligns both the header and its variable-length PID array.
    let mut buffer = vec![0usize; 130];
    loop {
        let ok = unsafe { QueryInformationJobObject(job, JobObjectBasicProcessIdList,
            buffer.as_mut_ptr().cast(), (buffer.len() * size_of::<usize>()) as u32, null_mut()) };
        if ok == 0 {
            if unsafe { GetLastError() } == ERROR_MORE_DATA && buffer.len() < 65536 {
                buffer.resize(buffer.len() * 2, 0);
                continue;
            }
            return Err(last_error());
        }
        let list = buffer.as_ptr().cast::<JOBOBJECT_BASIC_PROCESS_ID_LIST>();
        let pids = unsafe { std::slice::from_raw_parts((*list).ProcessIdList.as_ptr(), (*list).NumberOfProcessIdsInList as usize) };
        for &pid in pids {
            // SYNCHRONIZE is needed to wait on this exact process instance.
            let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | 0x0010_0000, 0, pid as u32) };
            if process.is_null() { continue; } // May have exited since the snapshot.
            let process = Handle(process);
            let mut belongs = 0;
            if unsafe { IsProcessInJob(process.0, job, &mut belongs) } == 0 || belongs == 0 { continue; }
            let mut name = vec![0u16; 32768];
            let mut length = name.len() as u32;
            if unsafe { QueryFullProcessImageNameW(process.0, 0, name.as_mut_ptr(), &mut length) } == 0 { continue; }
            if String::from_utf16_lossy(&name[..length as usize]).rsplit('\\').next()
                .is_some_and(|name| name.eq_ignore_ascii_case("Sinmai.exe")) {
                return Ok(Some(process));
            }
        }
        return Ok(None);
    }
}

/// Wait for the game session; maimai ends when Sinmai exits, even if its CMD remains.
/// `.bat`/`.lnk` hand off to other processes and exit early; children inherit the job, so we still see them.
/// Processes that elevate through UAC leave the job: run the launcher as admin if games need it.
pub fn run_and_wait(path: &str, stop_requested: &AtomicBool, ui_stop: &AtomicBool) -> Result<(), String> {
    let job = unsafe { CreateJobObjectW(null(), null()) };
    if job.is_null() {
        return Err(last_error());
    }
    let job = Handle(job);

    // Same `start` as before (own console for .bat, ShellExecute for .lnk), but suspended until it is in the job.
    let mut cmdline = wide(format!("cmd /C start \"\" \"{path}\"").as_ref());
    let dir = wide(folder(path)?.as_os_str());
    let mut si: STARTUPINFOW = unsafe { zeroed() };
    si.cb = size_of::<STARTUPINFOW>() as u32;
    let mut pi: PROCESS_INFORMATION = unsafe { zeroed() };
    let ok = unsafe {
        CreateProcessW(
            null(),
            cmdline.as_mut_ptr(),
            null(),
            null(),
            0,
            CREATE_SUSPENDED | CREATE_NO_WINDOW,
            null(),
            dir.as_ptr(),
            &si,
            &mut pi,
        )
    };
    if ok == 0 {
        return Err(last_error());
    }
    let (process, thread) = (Handle(pi.hProcess), Handle(pi.hThread));
    if unsafe { AssignProcessToJobObject(job.0, process.0) } == 0 {
        let e = last_error();
        unsafe { TerminateProcess(process.0, 1) };
        return Err(e);
    }
    unsafe { ResumeThread(thread.0) };

    let mut maimai = None;
    let mut maimai_exited = None;
    let mut cleaned = false;
    // Poll stop requests and job completion independently of WebView focus/timers.
    loop {
        if (stop_requested.swap(false, Ordering::SeqCst) || ui_stop.swap(false, Ordering::SeqCst)) && unsafe { TerminateJobObject(job.0, 0) } == 0 {
            return Err(last_error());
        }
        if maimai.is_none() { maimai = find_maimai(job.0)?; }
        if !cleaned && maimai.as_ref().is_some_and(|p| unsafe { WaitForSingleObject(p.0, 0) } == WAIT_OBJECT_0) {
            // Give the batch file a moment to run its normal shutdown commands.
            let exited = maimai_exited.get_or_insert_with(std::time::Instant::now);
            if exited.elapsed() >= Duration::from_millis(500) {
                if unsafe { TerminateJobObject(job.0, 0) } == 0 { return Err(last_error()); }
                cleaned = true;
            }
        }
        let mut info: JOBOBJECT_BASIC_ACCOUNTING_INFORMATION = unsafe { zeroed() };
        let ok = unsafe {
            QueryInformationJobObject(
                job.0,
                JobObjectBasicAccountingInformation,
                &mut info as *mut _ as *mut c_void,
                size_of::<JOBOBJECT_BASIC_ACCOUNTING_INFORMATION>() as u32,
                null_mut(),
            )
        };
        if ok == 0 {
            return Err(last_error());
        }
        if info.ActiveProcesses == 0 {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Puts the primary display back to its saved (registry) mode when dropped.
pub struct DisplayGuard(PathBuf);

#[derive(serde::Serialize, serde::Deserialize)]
struct SavedDisplay { device: String, mode: Display }

fn current_mode(device: &str) -> Result<DEVMODEW, String> {
    let name = wide(device.as_ref());
    let mut dm: DEVMODEW = unsafe { zeroed() };
    dm.dmSize = size_of::<DEVMODEW>() as u16;
    if unsafe { EnumDisplaySettingsW(name.as_ptr(), ENUM_CURRENT_SETTINGS, &mut dm) } == 0 {
        return Err(format!("No se pudo leer la pantalla {device}"));
    }
    Ok(dm)
}

fn prepare_mode(device: &str, desired: &Display) -> Result<DEVMODEW, String> {
    let mut dm = current_mode(device)?;
    let orientation = unsafe { dm.Anonymous1.Anonymous2.dmDisplayOrientation };
    let (w, h, o) = target_mode((dm.dmPelsWidth, dm.dmPelsHeight, orientation), desired);
    dm.dmPelsWidth = w;
    dm.dmPelsHeight = h;
    if desired.hz > 0 { dm.dmDisplayFrequency = desired.hz; }
    dm.Anonymous1.Anonymous2.dmDisplayOrientation = o;
    dm.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY | DM_DISPLAYORIENTATION;
    Ok(dm)
}

/// Read-only validation used by the launch confirmation and its Retry button.
pub fn validate_display(device: &str, desired: &Display) -> Result<String, String> {
    let dm = prepare_mode(device, desired)?;
    let o = unsafe { dm.Anonymous1.Anonymous2.dmDisplayOrientation };
    let rotation = match o { 0 => "normal", 1 => "vertical", 2 => "horizontal invertido", _ => "vertical invertido" };
    let label = format!("{} × {} · {} Hz · {rotation}", dm.dmPelsWidth, dm.dmPelsHeight, dm.dmDisplayFrequency);
    let name = wide(device.as_ref());
    let result = unsafe { ChangeDisplaySettingsExW(name.as_ptr(), &dm, null_mut(), CDS_TEST, null()) };
    if result != DISP_CHANGE_SUCCESSFUL { return Err(format!("{label}: no compatible con {device} (código {result})")); }
    Ok(label)
}

/// Change only the named launcher monitor. Profiles are dynamic, never firmware settings.
pub fn set_controller_display(device: &str, desired: &Display) -> Result<(), String> {
    let name = wide(device.as_ref());
    validate_display(device, desired)?;
    let dm = prepare_mode(device, desired)?;
    let current = current_mode(device)?;
    if (dm.dmPelsWidth, dm.dmPelsHeight, dm.dmDisplayFrequency, unsafe { dm.Anonymous1.Anonymous2.dmDisplayOrientation })
        == (current.dmPelsWidth, current.dmPelsHeight, current.dmDisplayFrequency, unsafe { current.Anonymous1.Anonymous2.dmDisplayOrientation }) { return Ok(()); }
    let result = unsafe { ChangeDisplaySettingsExW(name.as_ptr(), &dm, null_mut(), 0, null()) };
    if result != DISP_CHANGE_SUCCESSFUL {
        return Err(format!("No se pudo aplicar el modo en {device} (código {result})"));
    }
    Ok(())
}

impl Drop for DisplayGuard {
    fn drop(&mut self) {
        restore_display(&self.0);
    }
}

/// Changes the named launcher monitor and restores its exact previous mode afterward.
/// Changes are dynamic; the recovery record also covers a launcher crash.
pub fn apply_display_on(device: &str, d: &Display, marker: &Path) -> Result<Option<DisplayGuard>, String> {
    if *d == Display::default() {
        return Ok(None);
    }
    if marker.exists() {
        restore_display(marker);
        if marker.exists() {
            return Err("Hay una restauración de pantalla pendiente. Conecta el monitor anterior y reintenta, o vuelve a seleccionar el juego y elige Forzar y abrir juego para omitirla conservando el respaldo.".into());
        }
    }
    let dm = current_mode(device)?;
    let orientation = unsafe { dm.Anonymous1.Anonymous2.dmDisplayOrientation };
    // Keep a guard even if already in the requested mode: games can change it themselves.
    validate_display(device, d)?;
    let (native_w, native_h) = if orientation % 2 == 1 { (dm.dmPelsHeight, dm.dmPelsWidth) } else { (dm.dmPelsWidth, dm.dmPelsHeight) };
    let saved = SavedDisplay { device: device.to_string(), mode: Display { width: native_w, height: native_h, hz: dm.dmDisplayFrequency, rotation: Some(orientation * 90) } };
    crate::write_json(marker, &saved)?;
    let guard = DisplayGuard(marker.to_owned());
    set_controller_display(device, d)?;
    Ok(Some(guard))
}

/// Restore the saved monitor and mode; keep the record if that monitor is unavailable.
pub fn restore_display(marker: &Path) {
    let Ok(text) = std::fs::read_to_string(marker) else { return; };
    let result = if text.is_empty() {
        // Legacy crash markers used the primary monitor's registry mode.
        let r = unsafe { ChangeDisplaySettingsExW(null(), null(), null_mut(), 0, null()) };
        if r == DISP_CHANGE_SUCCESSFUL { Ok(()) } else { Err(format!("Restauración de pantalla: {r}")) }
    } else {
        serde_json::from_str::<SavedDisplay>(&text).map_err(|e| e.to_string())
            .and_then(|saved| set_controller_display(&saved.device, &saved.mode))
    };
    match result {
        Ok(()) => { let _ = std::fs::remove_file(marker); }
        Err(e) => eprintln!("No se pudo restaurar la pantalla; se conserva el respaldo: {e}"),
    }
}

#[cfg(test)]
mod display_tests {
    use super::*;
    #[test]
    fn maimai_exit_finishes_session_even_with_its_command_window_alive() {
        let root = std::env::temp_dir().join(format!("rythmfun-maimai-exit-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        // A real child executable with maimai's identity, followed by a lingering shell.
        let executable = root.join("Sinmai.exe");
        std::fs::copy("C:/Windows/System32/ping.exe", &executable).unwrap();
        let script = root.join("game.cmd");
        std::fs::write(&script, "@echo off\r\nSinmai.exe -n 2 127.0.0.1 >nul\r\nping -n 30 127.0.0.1 >nul\r\n").unwrap();
        let mut unrelated = std::process::Command::new("ping").args(["-n", "30", "127.0.0.1"])
            .stdout(std::process::Stdio::null()).creation_flags(CREATE_NO_WINDOW).spawn().unwrap();
        let stop = AtomicBool::new(false);
        let started = std::time::Instant::now();
        std::thread::scope(|scope| {
            scope.spawn(|| {
                while started.elapsed() < Duration::from_secs(5) && !stop.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(20));
                }
                stop.store(true, Ordering::SeqCst);
            });
            run_and_wait(script.to_str().unwrap(), &AtomicBool::new(false), &stop).unwrap();
            let unrelated_survived = unrelated.try_wait().unwrap().is_none();
            let _ = unrelated.kill();
            let _ = unrelated.wait();
            assert!(unrelated_survived, "maimai cleanup must only affect its own session");
            assert!(started.elapsed() >= Duration::from_secs(1), "must wait for Sinmai, not just the startup shell");
            assert!(started.elapsed() < Duration::from_secs(4), "Sinmai's exit must finish the session before the shell exits");
            stop.store(true, Ordering::SeqCst);
        });
        let _ = std::fs::remove_file(script);
        let _ = std::fs::remove_file(executable);
        let _ = std::fs::remove_dir(root);
    }
    #[test]
    fn ui_stop_terminates_the_game_job_without_stopping_other_processes() {
        let root = std::env::temp_dir().join(format!("rythmfun-stop-test-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let script = root.join("game.cmd");
        let ready = root.join("ready.txt");
        std::fs::write(&script, format!("@echo off\r\necho ready > \"{}\"\r\nping -n 30 127.0.0.1 >nul\r\n", ready.display())).unwrap();
        let mut unrelated = std::process::Command::new("ping").args(["-n", "30", "127.0.0.1"])
            .stdout(std::process::Stdio::null()).creation_flags(CREATE_NO_WINDOW).spawn().unwrap();
        let stop = AtomicBool::new(false);
        let started = std::time::Instant::now();
        std::thread::scope(|scope| {
            scope.spawn(|| {
                while !ready.exists() && started.elapsed() < Duration::from_secs(5) {
                    std::thread::sleep(Duration::from_millis(20));
                }
                stop.store(true, Ordering::SeqCst);
            });
            run_and_wait(script.to_str().unwrap(), &AtomicBool::new(false), &stop).unwrap();
        });
        let unrelated_survived = unrelated.try_wait().unwrap().is_none();
        let _ = unrelated.kill();
        let _ = unrelated.wait();
        assert!(ready.exists(), "game must start before the stop request");
        assert!(started.elapsed() < Duration::from_secs(6), "UI stop must not wait for normal game completion");
        assert!(unrelated_survived, "only processes belonging to the game may be stopped");
        let _ = std::fs::remove_file(ready);
        let _ = std::fs::remove_file(script);
        let _ = std::fs::remove_dir(root);
    }

    #[test]
    fn unresolved_restore_record_is_preserved_when_starting_on_another_monitor() {
        let marker = std::env::temp_dir().join(format!("rythmfun-display-recovery-{}.json", std::process::id()));
        let original = "{unresolved original monitor backup}";
        std::fs::write(&marker, original).unwrap();
        let result = apply_display_on("not-a-monitor", &Display { hz: 120, ..Default::default() }, &marker);
        assert!(result.err().unwrap().contains("pendiente"));
        assert_eq!(std::fs::read_to_string(&marker).unwrap(), original);
        std::fs::remove_file(marker).unwrap();
    }

    #[test]
    fn display_override_removes_recovery_block_but_still_checks_current_monitor() {
        let dir = std::env::temp_dir().join(format!("rythmfun-display-override-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let marker = dir.join("display-changed");
        let original = "{unavailable monitor backup}";
        std::fs::write(&marker, original).unwrap();
        let backup = crate::display_recovery::override_pending(&marker).unwrap().unwrap();
        let error = apply_display_on("not-a-monitor", &Display { hz: 120, ..Default::default() }, &marker)
            .err().unwrap();
        assert!(!error.contains("pendiente"), "old recovery must no longer block launch");
        assert!(error.contains("No se pudo leer la pantalla"), "current monitor must still be validated");
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), original);
        assert!(!marker.exists(), "failed validation must not create a new recovery record");
        std::fs::remove_file(backup).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}
