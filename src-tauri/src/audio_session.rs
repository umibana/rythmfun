//! A supervised endpoint bridge kept outside the game's Job Object.
use std::{path::{Path, PathBuf}, process::{Child, Command}, time::{Duration, Instant}};
use std::os::windows::process::CommandExt;

const HELPER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/RythmFun.HeadphoneVolume.exe"));

fn profile(root: &Path) -> &'static str {
    if root.join("chusanApp.exe").is_file() { "chuni" }
    else if root.join("modules/soundvoltex.dll").is_file() { "sdvx" }
    else { "generic" }
}

fn game_root(path: &Path) -> Result<PathBuf, String> {
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).ok_or("Ruta de juego inválida")?;
    if path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("lnk")) {
        // Pass the user path as data, never interpolate it into shell code.
        let output = Command::new("powershell.exe").args(["-NoProfile", "-NonInteractive", "-Command",
            "$s=(New-Object -ComObject WScript.Shell).CreateShortcut($env:RFL_AUDIO_SHORTCUT); [Console]::OutputEncoding=[Text.UTF8Encoding]::new($false); $s.WorkingDirectory; $s.TargetPath"])
            .env("RFL_AUDIO_SHORTCUT", path).creation_flags(0x08000000).output().map_err(|e| e.to_string())?;
        if !output.status.success() { return Err("No se pudo leer el destino del acceso directo para configurar su sonido".into()); }
        let lines = String::from_utf8_lossy(&output.stdout);
        let paths: Vec<_> = lines.lines().filter(|line| !line.trim().is_empty()).map(|line| PathBuf::from(line.trim())).collect();
        for candidate in &paths {
            if profile(candidate) != "generic" { return Ok(candidate.clone()); }
            if let Some(root) = candidate.parent() { if profile(root) != "generic" { return Ok(root.to_path_buf()); } }
        }
        if let Some(target) = paths.last() { if let Some(root) = target.parent() { return script_root(target, root); } }
    }
    script_root(path, parent)
}

fn script_root(path: &Path, parent: &Path) -> Result<PathBuf, String> {
    if profile(parent) != "generic" { return Ok(parent.to_path_buf()); }
    if profile(&parent.join("bin")) != "generic" { return Ok(parent.join("bin")); }
    // Common external wrappers use a quoted absolute pushd/cd/call/start target.
    // Inspect their paths without executing scripts during audio setup.
    if path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("bat") || ext.eq_ignore_ascii_case("cmd")) {
        if let Ok(bytes) = std::fs::read(path) {
            if bytes.len() <= 256 * 1024 {
                for line in String::from_utf8_lossy(&bytes).lines() {
                    let command = line.trim_start().trim_start_matches('@').to_ascii_lowercase();
                    if !["pushd ", "cd ", "call ", "start "].iter().any(|prefix| command.starts_with(prefix)) { continue; }
                    for quoted in line.split('"').skip(1).step_by(2) {
                        let target = Path::new(quoted);
                        if !target.is_absolute() { continue; }
                        if profile(target) != "generic" { return Ok(target.to_path_buf()); }
                        if let Some(root) = target.parent() { if profile(root) != "generic" { return Ok(root.to_path_buf()); } }
                    }
                }
            }
        }
    }
    Ok(parent.to_path_buf())
}

fn wait_ready(child: &mut Child, ready: &Path, timeout: Duration) -> Result<(), String> {
    let deadline = Instant::now() + timeout;
    loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            return Err(format!("El control de sonido no pudo iniciarse ({status}). Revisa RythmFun-HeadphoneVolume.log en los datos de la aplicación."));
        }
        if ready.is_file() { return Ok(()); }
        if Instant::now() >= deadline { return Err("El control de sonido no respondió; no se abrió el juego".into()); }
        std::thread::sleep(Duration::from_millis(25));
    }
}

pub struct AudioSession { child: Child, directory: PathBuf, finished: bool }
impl AudioSession {
    pub fn start(data: &Path, game_path: &str, base_percent: u8) -> Result<Option<Self>, String> {
        let root = game_root(Path::new(game_path))?;
        // Unchanged generic games require no endpoint, hardware support or helper.
        if profile(&root) == "generic" && base_percent >= 100 { return Ok(None); }
        use std::hash::{Hash, Hasher};
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        HELPER.hash(&mut hash);
        let helper_dir = data.join("audio").join(format!("{:x}", hash.finish()));
        std::fs::create_dir_all(&helper_dir).map_err(|e| e.to_string())?;
        let executable = helper_dir.join("RythmFun.HeadphoneVolume.exe");
        if !executable.is_file() || std::fs::read(&executable).map_err(|e| e.to_string())? != HELPER {
            std::fs::write(&executable, HELPER).map_err(|e| e.to_string())?;
        }
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|e| e.to_string())?.as_nanos();
        let directory = data.join("audio").join(format!("session-{}-{stamp}", std::process::id()));
        std::fs::create_dir(&directory).map_err(|e| e.to_string())?;
        let child = Command::new(executable).arg("--session").arg(profile(&root)).arg(&root)
            .arg(base_percent.min(100).to_string()).arg(directory.join("stop")).arg(directory.join("ready"))
            .arg(std::process::id().to_string()).creation_flags(0x08000000).spawn().map_err(|e| e.to_string())?;
        let mut session = Self { child, directory, finished: false };
        wait_ready(&mut session.child, &session.directory.join("ready"), Duration::from_secs(15))?;
        Ok(Some(session))
    }

    pub fn finish(mut self) -> Result<(), String> { self.stop() }

    fn stop(&mut self) -> Result<(), String> {
        if self.finished { return Ok(()); }
        std::fs::write(self.directory.join("stop"), b"stop").map_err(|e| e.to_string())?;
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(status) = self.child.try_wait().map_err(|e| e.to_string())? {
                self.finished = true;
                for name in ["stop", "ready"] { let _ = std::fs::remove_file(self.directory.join(name)); }
                let _ = std::fs::remove_dir(&self.directory);
                return if status.success() { Ok(()) } else { Err(format!("El control de sonido terminó con {status}; revisa su registro")) };
            }
            if Instant::now() >= deadline { return Err("El control de sonido sigue restaurando la salida; revisa su registro antes de abrir otro juego".into()); }
            std::thread::sleep(Duration::from_millis(25));
        }
    }
}
impl Drop for AudioSession {
    fn drop(&mut self) { if let Err(error) = self.stop() { eprintln!("Audio: {error}"); } }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(directory: &Path, ready: bool) -> Child {
        let test = format!("{}::session_fixture_process", module_path!().split_once("::").unwrap().1);
        Command::new(std::env::current_exe().unwrap()).args(["--exact", &test, "--nocapture"])
            .env("RFL_AUDIO_FIXTURE", directory).env("RFL_AUDIO_READY", if ready { "yes" } else { "no" })
            .creation_flags(0x08000000).spawn().unwrap()
    }
    #[test]
    fn session_fixture_process() {
        let Some(directory) = std::env::var_os("RFL_AUDIO_FIXTURE") else { return; };
        let directory = PathBuf::from(directory);
        if std::env::var("RFL_AUDIO_READY").unwrap() == "yes" { std::fs::write(directory.join("ready"), b"ready").unwrap(); }
        let deadline = Instant::now() + Duration::from_secs(10);
        while !directory.join("stop").is_file() {
            assert!(Instant::now() < deadline, "supervisor must stop its helper");
            std::thread::sleep(Duration::from_millis(10));
        }
        std::fs::write(directory.join("restored"), b"restored").unwrap();
    }
    #[test]
    fn guard_waits_for_restore_on_finish_and_on_failed_readiness() {
        for ready in [true, false] {
            let directory = std::env::temp_dir().join(format!("rfl-audio-guard-{}-{ready}", std::process::id()));
            std::fs::create_dir(&directory).unwrap();
            let mut session = AudioSession { child: fixture(&directory, ready), directory: directory.clone(), finished: false };
            let result = wait_ready(&mut session.child, &directory.join("ready"), Duration::from_millis(500));
            assert_eq!(result.is_ok(), ready);
            if ready { session.finish().unwrap(); } else { drop(session); }
            assert!(directory.join("restored").is_file(), "restoration must finish before game cleanup returns");
            std::fs::remove_file(directory.join("restored")).unwrap();
            std::fs::remove_dir(directory).unwrap();
        }
    }
    #[test]
    fn profile_requires_actual_neighboring_game_binaries() {
        let root = std::env::temp_dir().join(format!("rfl-audio-profile-{}", std::process::id()));
        std::fs::create_dir_all(root.join("modules")).unwrap();
        assert_eq!(profile(&root), "generic");
        std::fs::write(root.join("modules/soundvoltex.dll"), b"fixture").unwrap();
        assert_eq!(profile(&root), "sdvx");
        std::fs::write(root.join("chusanApp.exe"), b"fixture").unwrap();
        assert_eq!(profile(&root), "chuni");
        std::fs::remove_file(root.join("chusanApp.exe")).unwrap();
        std::fs::remove_file(root.join("modules/soundvoltex.dll")).unwrap();
        std::fs::remove_dir(root.join("modules")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
    #[test]
    fn unchanged_generic_game_needs_no_audio_endpoint_or_helper_files() {
        let data = std::env::temp_dir().join(format!("rfl-no-audio-data-{}", std::process::id()));
        assert!(AudioSession::start(&data, r"C:\unrelated\game.exe", 100).unwrap().is_none());
        assert!(!data.exists());
    }
    #[test]
    fn external_batch_wrapper_finds_quoted_native_game_root() {
        let root = std::env::temp_dir().join(format!("rfl-audio-wrapper-{}", std::process::id()));
        std::fs::create_dir_all(root.join("game")).unwrap();
        std::fs::write(root.join("game/chusanApp.exe"), b"fixture").unwrap();
        let script = root.join("launch.cmd");
        std::fs::write(&script, format!("@echo off\r\npushd \"{}\"\r\ncall launch.bat\r\n", root.join("game").display())).unwrap();
        assert_eq!(game_root(&script).unwrap(), root.join("game"));
        std::fs::remove_file(script).unwrap();
        std::fs::remove_file(root.join("game/chusanApp.exe")).unwrap();
        std::fs::remove_dir(root.join("game")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
    #[test]
    fn shortcut_uses_its_real_game_folder_for_native_headphones() {
        let root = std::env::temp_dir().join(format!("rfl-audio-shortcut-{}", std::process::id()));
        std::fs::create_dir_all(root.join("game")).unwrap();
        std::fs::write(root.join("game/chusanApp.exe"), b"fixture").unwrap();
        std::fs::write(root.join("game/launch.bat"), b"@exit /b 0").unwrap();
        let shortcut = root.join("Arcade.lnk");
        let status = Command::new("powershell.exe").args(["-NoProfile", "-NonInteractive", "-Command",
            "$s=(New-Object -ComObject WScript.Shell).CreateShortcut($env:RFL_TEST_LINK); $s.TargetPath=$env:RFL_TEST_TARGET; $s.WorkingDirectory=Split-Path $env:RFL_TEST_TARGET; $s.Save()"])
            .env("RFL_TEST_LINK", &shortcut).env("RFL_TEST_TARGET", root.join("game/launch.bat")).creation_flags(0x08000000).status().unwrap();
        assert!(status.success());
        assert_eq!(game_root(&shortcut).unwrap(), root.join("game"));
        for file in [shortcut, root.join("game/chusanApp.exe"), root.join("game/launch.bat")] { std::fs::remove_file(file).unwrap(); }
        std::fs::remove_dir(root.join("game")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
    #[test]
    fn helper_failure_without_ready_cannot_launch_a_game() {
        let mut child = Command::new("cmd").args(["/C", "exit", "7"]).creation_flags(0x08000000).spawn().unwrap();
        let absent = std::env::temp_dir().join(format!("rfl-no-ready-{}", std::process::id()));
        assert!(wait_ready(&mut child, &absent, Duration::from_secs(2)).is_err());
        assert_eq!(child.wait().unwrap().code(), Some(7));
    }
}
