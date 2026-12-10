use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

/// Display mode for a game. Zero / `None` keeps the current value (see the backend for details).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Display {
    pub width: u32,
    pub height: u32,
    pub hz: u32,
    pub rotation: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Game {
    pub name: String,
    pub path: String,
    pub image: String,
    pub pre: String,
    pub post: String,
    pub aime_path: String,
    pub display: Display,
    pub audio: Option<crate::game_audio::AudioSettings>,
    pub controller: Option<crate::controller_binding::ControllerBinding>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Card {
    pub id: String,
    pub name: String,
    pub number: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cards {
    pub active: String,
    pub cards: Vec<Card>,
}

impl Card {
    /// New card with a random 20-digit access code.
    pub fn random(name: String) -> Card {
        let digit = || char::from(b'0' + (js_sys::Math::random() * 10.0) as u8);
        Card {
            id: format!("{:x}{:x}", js_sys::Date::now() as u64, (js_sys::Math::random() * 1e9) as u64),
            name,
            number: (0..20).map(|_| digit()).collect(),
        }
    }

    pub fn is_valid(&self) -> bool {
        self.number.len() == 20 && self.number.bytes().all(|b| b.is_ascii_digit())
    }
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], catch)]
    async fn invoke(cmd: &str, args: JsValue) -> Result<JsValue, JsValue>;
}

#[wasm_bindgen(module = "/src/js/platform.js")]
extern "C" {
    #[wasm_bindgen(catch, js_name = readAsDataUrl)]
    async fn read_as_data_url_js(file: web_sys::File) -> Result<JsValue, JsValue>;
}

const STORAGE_KEY: &str = "games";

pub fn is_tauri() -> bool {
    js_sys::Reflect::has(&web_sys::window().unwrap(), &"__TAURI__".into()).unwrap_or(false)
}

pub fn js_err(e: JsValue) -> String {
    e.as_string()
        .or_else(|| e.dyn_ref::<js_sys::Error>().map(|e| String::from(e.message())))
        .unwrap_or_else(|| format!("{e:?}"))
}

pub async fn maimai_open(game_path: &str, full_profile: bool) -> Result<String, String> {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Args<'a> { game_path: &'a str, full_profile: bool }
    call("maimai_open", Args { game_path, full_profile }).await?.as_string().ok_or("Respuesta de NET no válida".into())
}
pub async fn maimai_poll(session: &str) -> Result<String, String> {
    #[derive(Serialize)] struct Args<'a> { session: &'a str }
    call("maimai_poll", Args { session }).await?.as_string().ok_or("Respuesta de NET no válida".into())
}
pub async fn maimai_save(data: &str, report: &str, filename: &str) -> Result<Option<String>, String> {
    #[derive(Serialize)] struct Args<'a> { data: &'a str, report: &'a str, filename: &'a str }
    Ok(call("maimai_save", Args { data, report, filename }).await?.as_string())
}

fn storage() -> web_sys::Storage {
    web_sys::window().unwrap().local_storage().unwrap().unwrap()
}

async fn call(cmd: &str, args: impl Serialize) -> Result<JsValue, String> {
    let args = serde_wasm_bindgen::to_value(&args).map_err(|e| e.to_string())?;
    invoke(cmd, args).await.map_err(js_err)
}

pub async fn remote_control(command: &str) -> Result<crate::remote_control::Status, String> {
    if !is_tauri() { return Ok(crate::remote_control::Status::default()); }
    let value = call(command, NoArgs {}).await?;
    serde_wasm_bindgen::from_value(value).map_err(|e| e.to_string())
}

pub async fn open_weather_source() -> Result<(), String> {
    call("open_weather_source", NoArgs {}).await.map(|_| ())
}

pub async fn sonos_snapshot(preferred: &str, seed: &str, refresh: bool) -> Result<crate::sonos::Snapshot, String> {
    if !is_tauri() { return Err("Sonos está disponible en la aplicación de Windows".into()); }
    #[derive(Serialize)]
    struct Args<'a> { preferred: &'a str, seed: &'a str, refresh: bool }
    let value = call("sonos_snapshot", Args { preferred, seed, refresh }).await?;
    serde_wasm_bindgen::from_value(value).map_err(|e| e.to_string())
}

pub async fn sonos_control(room: &str, action: &str) -> Result<(), String> {
    #[derive(Serialize)]
    struct Args<'a> { room: &'a str, action: &'a str }
    call("sonos_control", Args { room, action }).await.map(|_| ())
}

#[derive(Serialize)]
struct NoArgs {}

pub async fn load_games() -> Result<Vec<Game>, String> {
    if is_tauri() {
        let v = call("load_games", NoArgs {}).await?;
        serde_wasm_bindgen::from_value(v).map_err(|e| e.to_string())
    } else {
        let saved: Vec<Game> = storage()
            .get_item(STORAGE_KEY)
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        Ok(if saved.is_empty() { demo_games() } else { saved })
    }
}

/// Browser dev only: sample games shown while the saved list is empty, so the UI has content.
fn demo_games() -> Vec<Game> {
    [
        ("Taiko no Tatsujin", "taiko"),
        ("osu!", "osu"),
        ("Sound Voltex", "sdvx"),
        ("Chunithm", "chunithm"),
        ("maimai", "maimai"),
        ("beatmania IIDX", "iidx"),
    ]
    .into_iter()
    .map(|(name, id)| Game {
        name: name.into(),
        path: format!(r"C:\juegos\{id}.bat"),
        image: format!("assets/demo/{id}.svg"),
        ..Game::default()
    })
    .collect()
}

pub async fn save_games(games: &[Game]) -> Result<(), String> {
    if is_tauri() {
        #[derive(Serialize)]
        struct Args<'a> {
            games: &'a [Game],
        }
        call("save_games", Args { games }).await.map(|_| ())
    } else {
        let json = serde_json::to_string(games).map_err(|e| e.to_string())?;
        storage().set_item(STORAGE_KEY, &json).map_err(js_err)
    }
}

/// Resolves when the game (and its pre/post scripts) has finished.
pub async fn stop_game() -> Result<(), String> {
    if is_tauri() { call("stop_game", NoArgs {}).await.map(|_| ()) }
    else { Ok(()) }
}

pub async fn override_display_recovery() -> Result<Option<String>, String> {
    if !is_tauri() { return Err("La recuperación de pantalla está disponible en la aplicación de escritorio".into()); }
    let result = call("override_display_recovery", NoArgs {}).await?;
    serde_wasm_bindgen::from_value(result).map_err(|e| e.to_string())
}

pub async fn launch(game: &Game, force_display_recovery: bool) -> Result<(), String> {
    if is_tauri() {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Args<'a> {
            game: &'a Game,
            force_display_recovery: bool,
        }
        call("launch", Args { game, force_display_recovery }).await.map(|_| ())
    } else {
        leptos::logging::log!("launch (browser dev, not executed): {}", game.path);
        Ok(())
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct DisplayCheck { pub monitor: String, pub mode: String, pub compatible: bool, pub message: String, pub recovery_pending: bool }

pub async fn check_game_display(game: &Game) -> Result<DisplayCheck, String> {
    if is_tauri() {
        #[derive(Serialize)] struct Args<'a> { game: &'a Game }
        let result = call("check_game_display", Args { game }).await?;
        serde_wasm_bindgen::from_value(result).map_err(|e| e.to_string())
    } else {
        Ok(DisplayCheck { monitor: "Vista previa del navegador".into(), mode: if game.display.hz > 0 {
            let portrait = game.display.rotation.is_some_and(|r| r % 180 != 0);
            let (w, h) = if portrait { (game.display.height, game.display.width) } else { (game.display.width, game.display.height) };
            format!("{w} × {h} · {} Hz", game.display.hz)
        } else { "Mantener modo actual".into() }, compatible: true, message: "La compatibilidad real se comprueba en Windows".into(), recovery_pending: false })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub autostart: bool,
    pub always_on_top: bool,
    pub fullscreen: bool,
    pub noron_display: crate::noron_display::NoronDisplay,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct MajdataSong {
    pub id: u32,
    pub title: String,
    pub difficulties: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct MajdataInventory {
    pub songs: Vec<MajdataSong>,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct MajdataImportResult {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
    pub report_path: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MajdataArgs<'a> {
    game_path: &'a str,
}

pub async fn majdata_inventory(game_path: &str) -> Result<MajdataInventory, String> {
    let value = call("majdata_inventory", MajdataArgs { game_path }).await?;
    serde_wasm_bindgen::from_value(value).map_err(|e| e.to_string())
}

pub async fn import_majdata(game_path: &str) -> Result<MajdataImportResult, String> {
    let value = call("import_majdata", MajdataArgs { game_path }).await?;
    serde_wasm_bindgen::from_value(value).map_err(|e| e.to_string())
}

pub fn summarize_majdata_import(exit_code: i32, stdout: &str, stderr: &str) -> (String, bool) {
    let summary = stdout.lines().find(|line| line.starts_with("run="));
    let metric = |key: &str| -> Option<usize> {
        let prefix = format!("{key}=");
        summary?.split_whitespace()
            .find_map(|field| field.strip_prefix(&prefix)?.parse().ok())
    };
    if exit_code == 2 || exit_code < 0 {
        let reason = stderr.lines().find(|line| !line.trim().is_empty()).unwrap_or("");
        return (format!("No se pudo completar la importación. {reason}"), true);
    }
    let (Some(archives), Some(deployed), Some(failed)) = (metric("archives"), metric("deployed"), metric("failed")) else {
        return ("El importador terminó sin un resumen válido. Revisa los detalles.".into(), true);
    };
    if archives == 0 {
        return ("No se encontraron ZIP para importar.".into(), false);
    }
    let skipped = archives.saturating_sub(deployed.saturating_add(failed));
    let state = if exit_code == 0 { "completa" } else { "parcial" };
    let text = if failed == 0 {
        format!("Importación {state}: {deployed} nuevos; {skipped} ya importados u omitidos.")
    } else {
        format!("Importación {state}: {deployed} nuevos; {skipped} ya importados u omitidos; {failed} con errores.")
    };
    (text, exit_code != 0)
}

#[cfg(test)]
mod majdata_tests {
    use super::MajdataArgs;

    #[test]
    fn tauri_game_path_argument_uses_camel_case() {
        let args = MajdataArgs { game_path: r"C:\maimai\start.bat" };
        assert_eq!(serde_json::to_value(args).unwrap(), serde_json::json!({ "gamePath": r"C:\maimai\start.bat" }));
    }

    #[test]
    fn repeat_import_summary_counts_already_imported_archives() {
        let summary = super::summarize_majdata_import(1, "run=x archives=240 deployed=0 failed=6\n", "");
        assert_eq!(summary, ("Importación parcial: 0 nuevos; 234 ya importados u omitidos; 6 con errores.".into(), true));
    }

    #[test]
    fn partial_import_summary_separates_new_skipped_and_failed() {
        let summary = super::summarize_majdata_import(1, "run=x archives=240 deployed=4 failed=6\n", "");
        assert_eq!(summary, ("Importación parcial: 4 nuevos; 230 ya importados u omitidos; 6 con errores.".into(), true));
    }

    #[test]
    fn fatal_import_summary_shows_reason_without_fake_counts() {
        let summary = super::summarize_majdata_import(2, "", "import failed: MCM unavailable\n");
        assert_eq!(summary, ("No se pudo completar la importación. import failed: MCM unavailable".into(), true));
    }
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs { autostart: true, always_on_top: true, fullscreen: true, noron_display: Default::default() }
    }
}

const PREFS_KEY: &str = "prefs";

pub async fn load_prefs() -> Result<Prefs, String> {
    if is_tauri() {
        let v = call("load_prefs", NoArgs {}).await?;
        serde_wasm_bindgen::from_value(v).map_err(|e| e.to_string())
    } else {
        Ok(storage().get_item(PREFS_KEY).ok().flatten().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default())
    }
}

/// Saves and applies (window always-on-top, Windows startup entry). Browser dev only stores them.
pub async fn save_prefs(prefs: Prefs) -> Result<(), String> {
    if is_tauri() {
        #[derive(Serialize)]
        struct Args {
            prefs: Prefs,
        }
        call("save_prefs", Args { prefs }).await.map(|_| ())
    } else {
        let json = serde_json::to_string(&prefs).map_err(|e| e.to_string())?;
        storage().set_item(PREFS_KEY, &json).map_err(js_err)
    }
}

const CARDS_KEY: &str = "cards";

pub async fn load_cards() -> Result<Cards, String> {
    if is_tauri() {
        let v = call("load_cards", NoArgs {}).await?;
        serde_wasm_bindgen::from_value(v).map_err(|e| e.to_string())
    } else {
        Ok(storage().get_item(CARDS_KEY).ok().flatten().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default())
    }
}

pub async fn save_cards(cards: &Cards) -> Result<(), String> {
    if is_tauri() {
        #[derive(Serialize)]
        struct Args<'a> {
            cards: &'a Cards,
        }
        call("save_cards", Args { cards }).await.map(|_| ())
    } else {
        let json = serde_json::to_string(cards).map_err(|e| e.to_string())?;
        storage().set_item(CARDS_KEY, &json).map_err(js_err)
    }
}

/// Native file picker for the game script. Browser dev has none (path is typed).
pub async fn pick_game_path() -> Option<String> {
    let v = call("pick_game_path", NoArgs {}).await.ok()?;
    serde_wasm_bindgen::from_value(v).ok().flatten()
}

pub async fn read_as_data_url(file: web_sys::File) -> Result<String, String> {
    read_as_data_url_js(file).await.map_err(js_err)?.as_string().ok_or("imagen inválida".into())
}

pub async fn load_wallpaper(orientation: Option<&str>) -> Result<Option<String>, String> {
    let key = crate::wallpaper::storage_key(orientation)?;
    if is_tauri() {
        #[derive(Serialize)]
        struct Args<'a> { orientation: Option<&'a str> }
        let v = call("load_wallpaper", Args { orientation }).await?;
        serde_wasm_bindgen::from_value(v).map_err(|e| e.to_string())
    } else {
        storage().get_item(key).map_err(js_err)
    }
}

pub async fn save_wallpaper(wallpaper: Option<&str>, orientation: Option<&str>) -> Result<(), String> {
    let key = crate::wallpaper::storage_key(orientation)?;
    if is_tauri() {
        #[derive(Serialize)]
        struct Args<'a> {
            wallpaper: Option<&'a str>,
            orientation: Option<&'a str>,
        }
        call("save_wallpaper", Args { wallpaper, orientation }).await.map(|_| ())
    } else {
        // ponytail: localStorage caps around 5 MB; big wallpapers only fail in browser dev, not in Tauri.
        match wallpaper {
            Some(w) => storage().set_item(key, w).map_err(|_| "imagen demasiado grande para el navegador".into()),
            None => storage().remove_item(key).map_err(js_err),
        }
    }
}
