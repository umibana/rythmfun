use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

#[path = "../../src/controller_binding.rs"]
mod controller_binding;

#[path = "../../src/wallpaper.rs"]
mod wallpaper;

#[path = "../../src/noron_display.rs"]
mod noron_display;
#[path = "../../src/io4_report.rs"]
mod io4_report;

#[cfg(windows)]
mod win;
#[cfg(windows)]
mod controller_display;
#[cfg(test)]
#[path = "../../src/launch_dialog.rs"]
mod launch_dialog;
#[cfg(windows)]
mod controller;
#[cfg(windows)]
mod yuancon;
#[cfg(windows)]
mod controller_profile;
#[cfg(windows)]
mod io4_profile;
#[cfg(windows)]
mod io4_hid;
#[cfg(windows)]
mod io4_controller;
#[cfg(windows)]
mod controller_usb;
#[cfg(windows)]
mod controller_hid;
#[cfg(windows)]
mod supernova_protocol;
#[cfg(windows)]
mod supernova_serial;
mod activity;
mod display_recovery;
mod game_session;
#[path = "../../src/game_audio.rs"]
mod game_audio;
#[cfg(windows)]
mod audio_session;
#[cfg(windows)]
mod instance;
#[cfg(windows)]
mod noron_process;
mod majdata;
mod maimai;
mod sonos;
mod remote_control;
mod remote_input;

#[tauri::command]
fn open_weather_source(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener().open_url("https://open-meteo.com/", None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
fn controller_snapshot(app: AppHandle, window: WebviewWindow) -> serde_json::Value {
    #[cfg(windows)]
    {
        let mut snapshot = app.state::<controller::Controller>().snapshot();
        // Reuse the game/import reservation so no display change races with gameplay.
        if let Some(_idle) = activity::APP_ACTIVITY.try_acquire() {
            let profile = controller_display::select(snapshot.devices.iter().map(|d| (d.vendor_id, d.product_id)));
            if let Ok(Some(monitor)) = window.current_monitor() {
                if let Some(name) = monitor.name() {
                    app.state::<std::sync::Mutex<controller_display::State>>().lock().unwrap_or_else(|e| e.into_inner())
                        .sync(profile, name, |p, device| win::set_controller_display(device, &p.mode()));
                }
            }
        }
        if let Some(error) = &app.state::<std::sync::Mutex<controller_display::State>>().lock().unwrap_or_else(|e| e.into_inner()).error {
            snapshot.status.push_str(&format!(" · Pantalla: {error}"));
        }
        serde_json::to_value(snapshot).unwrap_or_default()
    }
    #[cfg(not(windows))]
    { let _ = (app, window); serde_json::json!({ "device": null, "raw": [], "actions": [], "status": "Entrada nativa disponible en Windows" }) }
}

/// Display mode for a game. Zero / `None` keeps the current value.
/// `width`×`height` is the unrotated mode (e.g. 1920×1080); rotation is in degrees.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Display {
    width: u32,
    height: u32,
    hz: u32,
    rotation: Option<u32>,
}

#[derive(Serialize)]
struct DisplayCheck { monitor: String, mode: String, compatible: bool, message: String, recovery_pending: bool }

#[cfg(windows)]
fn game_display(app: &AppHandle, game: &Game) -> Display {
    let selected = app.state::<std::sync::Mutex<controller_display::State>>().lock().unwrap_or_else(|e| e.into_inner()).selected();
    controller_display::launch_mode(game.display, selected.map(|(profile, _)| profile))
}

#[tauri::command]
fn check_game_display(app: AppHandle, window: WebviewWindow, game: Game) -> Result<DisplayCheck, String> {
    #[cfg(windows)]
    {
        let monitor = window.current_monitor().map_err(|e| e.to_string())?
            .and_then(|m| m.name().cloned()).ok_or("No se pudo detectar el monitor. Conéctalo y reintenta.")?;
        let desired = game_display(&app, &game);
        let recovery_pending = config_file(&app, "display-changed")?.try_exists().map_err(|e| e.to_string())?;
        let result = win::validate_display(&monitor, &desired);
        let (width, height, orientation) = target_mode((0, 0, 0), &desired);
        let mode = if desired == Display::default() { "Mantener modo actual".into() }
            else { format!("{width} × {height} · {} Hz · {}", desired.hz, match orientation { 0 => "normal", 1 => "vertical", 2 => "horizontal invertido", _ => "vertical invertido" }) };
        Ok(match result {
            Ok(label) => DisplayCheck { monitor, mode: label, compatible: true, message: "Modo compatible".into(), recovery_pending },
            Err(message) => DisplayCheck { monitor, mode, compatible: false, message, recovery_pending },
        })
    }
    #[cfg(not(windows))]
    { let _ = (app, window, game); Err("La comprobación de pantalla requiere Windows".into()) }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Game {
    name: String,
    path: String,
    image: String,
    /// Scripts run (and waited for) before / after the game.
    pre: String,
    post: String,
    /// Where segatools reads the card number (`[aime] aimePath`); relative to the game folder.
    aime_path: String,
    display: Display,
    audio: Option<game_audio::AudioSettings>,
    controller: Option<controller_binding::ControllerBinding>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Card {
    id: String,
    name: String,
    number: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Cards {
    active: String,
    cards: Vec<Card>,
}

/// Launcher-wide switches, set from Settings.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Prefs {
    autostart: bool,
    always_on_top: bool,
    fullscreen: bool,
    noron_display: noron_display::NoronDisplay,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs { autostart: true, always_on_top: true, fullscreen: true, noron_display: Default::default() }
    }
}

fn read_json<T: DeserializeOwned + Default>(file: &Path) -> Result<T, String> {
    match std::fs::read_to_string(file) {
        Ok(s) => serde_json::from_str(&s).map_err(|e| e.to_string()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(e.to_string()),
    }
}

/// Write to a temp file then rename, so a crash mid-write never truncates the file.
fn write_atomic(file: &Path, contents: impl AsRef<[u8]>) -> Result<(), String> {
    let mut tmp = file.as_os_str().to_owned();
    tmp.push(".tmp");
    std::fs::write(&tmp, contents).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, file).map_err(|e| e.to_string())
}

fn write_json<T: Serialize>(file: &Path, value: &T) -> Result<(), String> {
    write_atomic(file, serde_json::to_string_pretty(value).map_err(|e| e.to_string())?)
}

fn config_file(app: &AppHandle, name: &str) -> Result<PathBuf, String> {
    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join(name))
}

/// Wallpaper is kept as a data URL in its own file so games.json stays small.
#[tauri::command]
fn load_wallpaper(app: AppHandle, orientation: Option<String>) -> Result<Option<String>, String> {
    let key = wallpaper::storage_key(orientation.as_deref())?;
    match std::fs::read_to_string(config_file(&app, &format!("{key}.txt"))?) {
        Ok(s) => Ok(Some(s)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

#[tauri::command]
fn save_wallpaper(app: AppHandle, wallpaper: Option<String>, orientation: Option<String>) -> Result<(), String> {
    let key = wallpaper::storage_key(orientation.as_deref())?;
    let file = config_file(&app, &format!("{key}.txt"))?;
    match wallpaper {
        Some(w) => std::fs::write(file, w).map_err(|e| e.to_string()),
        None => match std::fs::remove_file(file) {
            Err(e) if e.kind() != ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        },
    }
}

#[tauri::command]
fn load_games(app: AppHandle) -> Result<Vec<Game>, String> {
    read_json(&config_file(&app, "games.json")?)
}

#[tauri::command]
fn save_games(app: AppHandle, games: Vec<Game>) -> Result<(), String> {
    write_json(&config_file(&app, "games.json")?, &games)
}

#[tauri::command]
fn load_cards(app: AppHandle) -> Result<Cards, String> {
    read_json(&config_file(&app, "cards.json")?)
}

#[tauri::command]
fn save_cards(app: AppHandle, cards: Cards) -> Result<(), String> {
    write_json(&config_file(&app, "cards.json")?, &cards)
}

fn load_prefs_file(app: &AppHandle) -> Prefs {
    config_file(app, "prefs.json").and_then(|f| read_json(&f)).unwrap_or_default()
}

fn apply_prefs(app: &AppHandle, p: Prefs) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("main") {
        w.set_always_on_top(p.always_on_top).map_err(|e| e.to_string())?;
        w.set_fullscreen(p.fullscreen).map_err(|e| e.to_string())?;
    }
    // Embedded standalone builds can start at login even with debug assertions.
    // Dev-server builds cannot run independently, so leave their startup entry alone.
    #[cfg(any(not(debug_assertions), feature = "custom-protocol"))]
    {
        use tauri_plugin_autostart::ManagerExt;
        let auto = app.autolaunch();
        // Refresh the current executable path: is_enabled only checks entry presence,
        // so it can report true for a launcher that has moved or been replaced.
        let r = if p.autostart { auto.enable() } else { auto.disable() };
        r.map_err(|e| format!("Inicio con Windows: {e}"))?;
    }
    Ok(())
}

#[tauri::command]
fn load_prefs(app: AppHandle) -> Prefs {
    load_prefs_file(&app)
}

#[tauri::command]
fn save_prefs(app: AppHandle, mut prefs: Prefs) -> Result<(), String> {
    prefs.noron_display = prefs.noron_display.normalized();
    write_json(&config_file(&app, "prefs.json")?, &prefs)?;
    apply_prefs(&app, prefs)
}

fn valid_card_number(n: &str) -> bool {
    n.len() == 20 && n.bytes().all(|b| b.is_ascii_digit())
}

/// Writes the active card to the game's aime.txt. No path or no active card: nothing to do.
fn write_card(app: &AppHandle, game: &Game) -> Result<(), String> {
    if game.aime_path.is_empty() {
        return Ok(());
    }
    let cards: Cards = read_json(&config_file(app, "cards.json")?)?;
    let Some(card) = cards.cards.iter().find(|c| c.id == cards.active) else { return Ok(()) };
    if !valid_card_number(&card.number) {
        return Err(format!("La tarjeta «{}» no tiene 20 dígitos", card.name));
    }
    // `join` keeps an absolute aime_path as is.
    let file = Path::new(&game.path).parent().unwrap_or(Path::new("")).join(&game.aime_path);
    write_atomic(&file, format!("{}\n", card.number)).map_err(|e| format!("No se pudo escribir {}: {e}", file.display()))
}

/// Mode to request, given the current one (`w`, `h`, orientation 0..=3 as in DEVMODE) and the game's wish.
/// DEVMODE wants width/height as seen after rotation, so odd orientations swap them.
#[cfg_attr(not(windows), allow(dead_code))] // used by win.rs and tests
fn target_mode((cw, ch, co): (u32, u32, u32), d: &Display) -> (u32, u32, u32) {
    let native = if co % 2 == 1 { (ch, cw) } else { (cw, ch) };
    let (w, h) = if d.width > 0 && d.height > 0 { (d.width, d.height) } else { native };
    let o = d.rotation.map_or(co, |r| r / 90 % 4);
    if o % 2 == 1 { (h, w, o) } else { (w, h, o) }
}

fn run_script(path: &str, when: &str) -> Result<(), String> {
    if path.is_empty() {
        return Ok(());
    }
    #[cfg(windows)]
    let r = win::run_script(path);
    #[cfg(not(windows))]
    let r = std::process::Command::new("sh").arg(path).status().map_err(|e| e.to_string()).and_then(|s| {
        if s.success() { Ok(()) } else { Err(format!("terminó con {s}")) }
    });
    r.map_err(|e| format!("Script {when}: {e}"))
}

#[cfg(windows)]
fn run_game(app: &AppHandle, game: &Game, stop: &std::sync::atomic::AtomicBool) -> Result<(), String> {
    win::run_and_wait(&game.path, &app.state::<controller::Controller>().stop_requested, stop)
} // _display restores the mode here, even if the game failed to start.

/// Dev on macOS/Linux: just open it, no waiting or display changes.
#[cfg(not(windows))]
fn run_game(app: &AppHandle, game: &Game, _stop: &std::sync::atomic::AtomicBool) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener().open_path(&game.path, None::<&str>).map_err(|e| e.to_string())
}

/// card → pre script → display mode → game (until its whole process tree exits) → restore display → post script.
fn play(app: &AppHandle, game: &Game, display_device: Option<&str>, stop: &std::sync::atomic::AtomicBool) -> Result<(), String> {
    write_card(app, game)?;
    run_script(&game.pre, "antes")?;
    #[cfg(windows)]
    {
        let ndx_connected = app.state::<controller::Controller>().snapshot().devices.iter()
            .any(|device| device.vendor_id == 0x0ca3 && device.product_id == 0x0021);
        if noron_process::required(game.controller.as_ref().map(|binding| binding.id.as_str()), ndx_connected) {
            noron_process::close_configuration_app()?;
        }
    }
    #[cfg(windows)]
    let _display = win::apply_display_on(display_device.ok_or("No se pudo detectar el monitor del juego")?, &game_display(app, game), &config_file(app, "display-changed")?)?;
    #[cfg(windows)]
    let audio = audio_session::AudioSession::start(&app.path().app_local_data_dir().map_err(|e| e.to_string())?, &game.path,
        game_audio::effective_audio(game.audio, &game.name, &game.path).base_percent)?;
    #[cfg(not(windows))]
    let _ = display_device;
    let played = if stop.load(std::sync::atomic::Ordering::SeqCst) { Ok(()) }
        else { run_game(app, game, stop) };
    #[cfg(windows)]
    let restored = audio.map_or(Ok(()), audio_session::AudioSession::finish);
    #[cfg(not(windows))]
    let restored: Result<(), String> = Ok(());
    let post = run_script(&game.post, "después");
    played.and(restored).and(post)
}

/// Resolves when the game has exited, so the UI knows the launcher is back.
#[tauri::command]
async fn launch(app: AppHandle, window: WebviewWindow, game: Game, force_display_recovery: Option<bool>) -> Result<(), String> {
    let activity = activity::APP_ACTIVITY
        .try_acquire()
        .ok_or_else(|| "Ya hay un juego o una importación en curso".to_string())?;
    #[cfg(windows)]
    let display_device = window.current_monitor().map_err(|e| e.to_string())?
        .and_then(|m| m.name().cloned()).ok_or("No se pudo detectar el monitor. Conéctalo y reintenta.")?;
    let _ = window.set_always_on_top(false);
    let res = tauri::async_runtime::spawn_blocking(move || {
        // Keep the reservation in the blocking task even if its async caller is dropped.
        let _activity = activity;
        if force_display_recovery.unwrap_or(false) {
            display_recovery::override_pending(&config_file(&app, "display-changed")?)?;
        }
        let session = game_session::GAME_SESSIONS.start();
        #[cfg(windows)]
        let controller = app.state::<controller::Controller>();
        #[cfg(windows)]
        let _suspension = controller.suspend()?;
        #[cfg(windows)]
        let device = Some(display_device.as_str());
        #[cfg(not(windows))]
        let device = None;
        play(&app, &game, device, &session.stop)
    }).await.map_err(|e| e.to_string()).and_then(|r| r);
    let _ = window.set_always_on_top(load_prefs_file(window.app_handle()).always_on_top);
    let _ = window.set_focus();
    res
}

#[tauri::command]
fn stop_game() -> Result<(), String> {
    if game_session::GAME_SESSIONS.request_stop() { Ok(()) }
    else { Err("No hay un juego en ejecución".into()) }
}

#[tauri::command]
fn override_display_recovery(app: AppHandle) -> Result<Option<String>, String> {
    let _activity = activity::APP_ACTIVITY.try_acquire()
        .ok_or("Espera a que termine el juego o la importación antes de cambiar la recuperación de pantalla")?;
    display_recovery::override_pending(&config_file(&app, "display-changed")?)
        .map(|backup| backup.map(|path| path.to_string_lossy().into_owned()))
}

#[tauri::command]
async fn pick_game_path(app: AppHandle) -> Option<String> {
    app.dialog()
        .file()
        .add_filter("Juego", &["bat", "lnk", "exe"])
        .blocking_pick_file()
        .and_then(|p| p.into_path().ok())
        .map(|p| p.to_string_lossy().into_owned())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Acquire before Tauri setup starts the USB reader. Keep the handle alive
    // until the application exits, including while its controller is suspended.
    #[cfg(windows)]
    let _instance = match instance::acquire() {
        Ok(Some(instance)) => instance,
        Ok(None) => return,
        Err(error) => {
            eprintln!("No se pudo reservar la instancia del launcher: {error}");
            return;
        }
    };
    tauri::Builder::default()
        .manage(remote_control::RemoteControl::default())
        .manage(maimai::ExportState::default())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .setup(|app| {
            if let Err(error) = app.state::<remote_control::RemoteControl>().initialize(config_file(app.handle(), "remote-control.json")?) {
                eprintln!("Control desde el teléfono: {error}");
            }
            app.manage(std::sync::Arc::new(std::sync::Mutex::new(sonos::SonosState::with_cache(app.path().app_config_dir()?.join("sonos-devices.json")))));
            #[cfg(windows)]
            app.manage(controller::Controller::new()?);
            #[cfg(windows)]
            app.manage(std::sync::Mutex::new(controller_display::State::default()));
            // A crash mid-game leaves the game's display mode on; undo it.
            #[cfg(windows)]
            win::restore_display(&config_file(app.handle(), "display-changed")?);
            if let Err(e) = apply_prefs(app.handle(), load_prefs_file(app.handle())) {
                eprintln!("prefs: {e}");
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            remote_control::remote_control_status,
            remote_control::remote_control_start,
            remote_control::remote_control_stop,
            sonos::sonos_snapshot,
            sonos::sonos_control,
            controller_snapshot,
            check_game_display,
            open_weather_source,
            load_games,
            save_games,
            load_cards,
            save_cards,
            load_prefs,
            save_prefs,
            load_wallpaper,
            save_wallpaper,
            launch,
            stop_game,
            override_display_recovery,
            pick_game_path,
            majdata::majdata_inventory,
            majdata::import_majdata,
            maimai::maimai_open,
            maimai::maimai_poll,
            maimai::maimai_submit,
            maimai::maimai_save
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn older_prefs_open_fullscreen() {
        let prefs: Prefs = serde_json::from_str(r#"{"autostart":false,"always_on_top":false}"#).unwrap();
        assert!(prefs.fullscreen);
        assert!(!prefs.autostart);
        assert!(!prefs.always_on_top);
    }

    #[test]
    fn fullscreen_can_be_disabled_in_saved_prefs() {
        let prefs: Prefs = serde_json::from_str(r#"{"fullscreen":false}"#).unwrap();
        assert!(!prefs.fullscreen);
        assert!(prefs.autostart);
    }

    #[test]
    fn missing_file_is_empty_and_round_trip_works() {
        let dir = std::env::temp_dir().join(format!("rfl-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("games.json");
        let _ = std::fs::remove_file(&file);

        assert_eq!(read_json::<Vec<Game>>(&file).unwrap(), vec![]);

        let games = vec![Game { name: "osu".into(), path: r"C:\games\osu.lnk".into(), image: "data:image/png;base64,AA==".into(), ..Game::default() }];
        write_json(&file, &games).unwrap();
        assert_eq!(read_json::<Vec<Game>>(&file).unwrap(), games);

        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn old_games_json_still_loads() {
        let g: Vec<Game> = serde_json::from_str(r#"[{"name":"a","path":"b","image":""}]"#).unwrap();
        assert_eq!(g[0].display, Display::default());
        assert_eq!(g[0].controller, None);
    }

    #[test]
    fn controller_association_survives_game_save_and_reload() {
        let games: Vec<Game> = serde_json::from_str(r#"[{"name":"Chunithm","path":"launch.bat","controller":{"id":"hid:0e8f:1231","name":"TASOLLER PLUS"}}]"#).unwrap();
        let saved = serde_json::to_string(&games).unwrap();
        let reloaded: Vec<Game> = serde_json::from_str(&saved).unwrap();
        assert_eq!(reloaded, games);
        assert_eq!(reloaded[0].controller.as_ref().unwrap().id, "hid:0e8f:1231");
    }

    #[test]
    fn card_number_needs_20_digits() {
        assert!(valid_card_number("01234567890123456789"));
        assert!(!valid_card_number("0123456789012345678"));
        assert!(!valid_card_number("0123456789012345678x"));
    }

    #[test]
    fn target_mode_swaps_for_portrait() {
        let keep = Display::default();
        let portrait = Display { rotation: Some(90), ..keep };
        let res = Display { width: 1280, height: 720, ..keep };
        // landscape 1920x1080 → portrait keeps the panel mode, swapped for DEVMODE
        assert_eq!(target_mode((1920, 1080, 0), &portrait), (1080, 1920, 1));
        // already portrait, only resolution changes: stays portrait
        assert_eq!(target_mode((1080, 1920, 1), &res), (720, 1280, 1));
        // back to landscape from portrait
        assert_eq!(target_mode((1080, 1920, 3), &Display { rotation: Some(0), ..keep }), (1920, 1080, 0));
        assert_eq!(target_mode((1920, 1080, 0), &keep), (1920, 1080, 0));
    }
}
