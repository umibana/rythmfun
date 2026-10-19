#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_only_enabled_difficulties_and_keeps_titles() {
        let xml = r#"<MusicData><name><id>90001</id><str>Chart &amp; Song</str></name><notesData>
            <Notes><isEnable>true</isEnable></Notes>
            <Notes><isEnable>false</isEnable></Notes>
            <Notes><isEnable>true</isEnable></Notes>
            <Notes><isEnable>false</isEnable></Notes>
            <Notes><isEnable>true</isEnable></Notes>
        </notesData></MusicData>"#;
        let chart = parse_music_xml(xml).unwrap();
        assert_eq!(chart.id, 90001);
        assert_eq!(chart.title, "Chart & Song");
        assert_eq!(chart.difficulties, vec!["Basic", "Expert", "Re:Master"]);
        assert_eq!(decode_xml("Rock &#38; Roll &#x266B;"), "Rock & Roll ♫");
    }

    #[test]
    fn rejects_music_xml_without_a_title_or_numeric_id() {
        assert!(parse_music_xml("<MusicData><name><id>x</id><str>Song</str></name></MusicData>").is_err());
        assert!(parse_music_xml("<MusicData><name><id>1</id><str> </str></name></MusicData>").is_err());
    }

    #[test]
    fn inventory_reads_c001_without_requiring_import_tools() {
        let root = test_root();
        let package = root.join("Package");
        let song = package.join("options/C001/music/music090001");
        std::fs::create_dir_all(&song).unwrap();
        std::fs::write(package.join("Sinmai.exe"), []).unwrap();
        std::fs::write(package.join("options/C001/music/MusicSort.xml"), "<SortList />").unwrap();
        std::fs::write(song.join("Music.xml"), r#"<MusicData><name><id>90001</id><str>Installed</str></name><notesData><Notes><isEnable>true</isEnable></Notes><Notes><isEnable>false</isEnable></Notes><Notes><isEnable>true</isEnable></Notes></notesData></MusicData>"#).unwrap();

        let found = inventory(&package).unwrap();
        assert_eq!(found.songs.len(), 1);
        assert_eq!(found.songs[0].difficulties, vec!["Basic", "Expert"]);
        assert!(import_paths(&package).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn importer_uses_portable_python_under_its_tool_folder() {
        let root = test_root();
        let package = root.join("Package");
        let c001 = package.join("options/C001/music");
        let tools = root.join("Modding-tools/majdata-import");
        let mcm = root.join("Modding-tools/MaiChartManager_26.3.0.0");
        std::fs::create_dir_all(&c001).unwrap();
        std::fs::create_dir_all(tools.join("python")).unwrap();
        std::fs::create_dir_all(&mcm).unwrap();
        std::fs::write(package.join("Sinmai.exe"), []).unwrap();
        std::fs::write(c001.join("MusicSort.xml"), "<SortList />").unwrap();
        std::fs::write(tools.join("python/python.exe"), []).unwrap();
        std::fs::write(tools.join("import_majdata.py"), "").unwrap();
        std::fs::write(mcm.join("MaiChartManager.CLI.exe"), []).unwrap();

        let (_, python, importer, resolved_mcm) = import_paths(&package).unwrap();
        assert_eq!(python, tools.join("python/python.exe"));
        assert_eq!(importer, tools.join("import_majdata.py"));
        assert_eq!(resolved_mcm, mcm);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn report_path_keeps_directory_names_containing_and() {
        let report = import_report_path(r"reports: C:\Charts and Games\音楽\Package\majdata\import-reports\run.json and .csv");
        assert_eq!(report.as_deref(), Some(r"C:\Charts and Games\音楽\Package\majdata\import-reports\run.json"));
    }

    fn test_root() -> PathBuf {
        let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        std::env::temp_dir().join(format!("rfl-majdata-{}-{nonce}", std::process::id()))
    }
}
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tauri_plugin_dialog::DialogExt;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Song {
    pub id: u32,
    pub title: String,
    pub difficulties: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Inventory {
    pub songs: Vec<Song>,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ImportResult {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
    pub report_path: Option<String>,
}

/// Parse only the fields needed by the installed-chart list.
fn parse_music_xml(xml: &str) -> Result<Song, String> {
    let name = element(xml, "name").ok_or_else(|| "Music.xml no contiene nombre".to_string())?;
    let id = element(name, "id")
        .and_then(|value| decode_xml(value).trim().parse::<u32>().ok())
        .filter(|id| *id > 0)
        .ok_or_else(|| "Music.xml no contiene un ID válido".to_string())?;
    let title = element(name, "str").map(decode_xml).unwrap_or_default();
    let title = title.trim().to_string();
    if title.is_empty() {
        return Err("Music.xml no contiene un título".into());
    }

    let mut difficulties = Vec::new();
    if let Some(notes_data) = element(xml, "notesData") {
        let mut rest = notes_data;
        let mut index = 0;
        while let Some(notes) = element(rest, "Notes") {
            let names = ["Basic", "Advanced", "Expert", "Master", "Re:Master"];
            if element(notes, "isEnable").is_some_and(|value| decode_xml(value).trim().eq_ignore_ascii_case("true")) {
                if let Some(name) = names.get(index) {
                    difficulties.push((*name).to_string());
                }
            }
            let Some((_, after)) = split_element(rest, "Notes") else { break };
            rest = after;
            index += 1;
        }
    }
    Ok(Song { id, title, difficulties })
}

fn split_element<'a>(xml: &'a str, tag: &str) -> Option<(&'a str, &'a str)> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find(&close)? + start;
    Some((&xml[start..end], &xml[end + close.len()..]))
}

fn element<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    split_element(xml, tag).map(|(value, _)| value)
}

fn decode_xml(value: &str) -> String {
    let mut decoded = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(start) = rest.find('&') {
        decoded.push_str(&rest[..start]);
        let entity = &rest[start..];
        let Some(end) = entity.find(';') else {
            decoded.push_str(entity);
            return decoded;
        };
        let token = &entity[1..end];
        let character = match token {
            "amp" => Some('&'), "lt" => Some('<'), "gt" => Some('>'),
            "quot" => Some('"'), "apos" => Some('\''),
            value if value.starts_with("#x") || value.starts_with("#X") =>
                u32::from_str_radix(&value[2..], 16).ok().and_then(char::from_u32),
            value if value.starts_with('#') => value[1..].parse::<u32>().ok().and_then(char::from_u32),
            _ => None,
        };
        if let Some(character) = character {
            decoded.push(character);
        } else {
            decoded.push_str(&entity[..=end]);
        }
        rest = &entity[end + 1..];
    }
    decoded.push_str(rest);
    decoded
}

fn package_from_path(path: &Path) -> Option<PathBuf> {
    let start = if path.is_dir() { path } else { path.parent()? };
    for ancestor in start.ancestors() {
        if ancestor.file_name().is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case("Package"))
            && ancestor.join("Sinmai.exe").is_file()
        {
            return Some(ancestor.to_path_buf());
        }
        let package = ancestor.join("Package");
        if package.join("Sinmai.exe").is_file() {
            return Some(package);
        }
    }
    None
}

fn validate_c001(package: &Path) -> Result<(), String> {
    if !package.join("Sinmai.exe").is_file() {
        return Err("No encontré Package\\Sinmai.exe. Selecciona la carpeta Package correcta.".into());
    }
    let c001 = package.join("options").join("C001");
    if !c001.join("music").is_dir() || !c001.join("music").join("MusicSort.xml").is_file() {
        return Err("C001 no está configurado: falta options\\C001\\music\\MusicSort.xml.".into());
    }
    Ok(())
}

fn import_paths(package: &Path) -> Result<(PathBuf, PathBuf, PathBuf, PathBuf), String> {
    validate_c001(package)?;
    let root = package.parent().ok_or_else(|| "No pude determinar la carpeta principal del juego".to_string())?;
    let tools = root.join("Modding-tools").join("majdata-import");
    let python = tools.join("python").join("python.exe");
    let importer = tools.join("import_majdata.py");
    let mcm = root.join("Modding-tools").join("MaiChartManager_26.3.0.0");
    if !python.is_file() {
        return Err(format!("No encontré Python portátil: {}", python.display()));
    }
    if !importer.is_file() {
        return Err(format!("No encontré el importador: {}", importer.display()));
    }
    if !mcm.join("MaiChartManager.CLI.exe").is_file() {
        return Err(format!("No encontré MaiChartManager: {}", mcm.display()));
    }
    Ok((root.to_path_buf(), python, importer, mcm))
}

fn inventory(package: &Path) -> Result<Inventory, String> {
    validate_c001(package)?;
    let music = package.join("options").join("C001").join("music");
    let entries = std::fs::read_dir(&music).map_err(|error| format!("No se pudo leer C001: {error}"))?;
    let mut directories = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect::<Vec<_>>();
    directories.sort();
    let mut songs = Vec::new();
    let mut warnings = Vec::new();
    for directory in directories {
        let file = directory.join("Music.xml");
        if !file.is_file() {
            continue;
        }
        let result = std::fs::read_to_string(&file)
            .map_err(|error| error.to_string())
            .and_then(|xml| parse_music_xml(&xml));
        match result {
            Ok(song) if !song.difficulties.is_empty() => songs.push(song),
            Ok(_) => {}
            Err(error) => warnings.push(format!("{}: {error}", file.display())),
        }
    }
    songs.sort_by(|left, right| left.title.to_lowercase().cmp(&right.title.to_lowercase()));
    Ok(Inventory { songs, warnings })
}

fn run_import(package: &Path) -> Result<ImportResult, String> {
    let (root, python, importer, mcm) = import_paths(package)?;
    let mut command = std::process::Command::new(python);
    command
        .arg(importer)
        .arg("--package")
        .arg(package)
        .arg("--mcm-dir")
        .arg(mcm)
        .current_dir(&root);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    let output = command.output().map_err(|error| format!("No se pudo iniciar el importador: {error}"))?;
    let exit_code = output.status.code().unwrap_or(-1);
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    let report_path = import_report_path(&stdout);
    Ok(ImportResult { exit_code, stdout, stderr, report_path })
}

fn import_report_path(stdout: &str) -> Option<String> {
    stdout.lines().find_map(|line| {
        line.strip_prefix("reports: ")
            .and_then(|value| value.strip_suffix(" and .csv"))
            .map(|path| path.trim().to_string())
    })
}

fn resolve_package(app: &tauri::AppHandle, game_path: &str) -> Result<PathBuf, String> {
    let path = Path::new(game_path);
    if path.extension().is_some_and(|extension| extension.to_string_lossy().eq_ignore_ascii_case("lnk")) {
        let selected = app.dialog().file().blocking_pick_folder()
            .and_then(|path| path.into_path().ok())
            .ok_or_else(|| "No se seleccionó una carpeta del juego".to_string())?;
        return package_from_path(&selected)
            .ok_or_else(|| "La carpeta seleccionada no contiene Package\\Sinmai.exe".into());
    }
    package_from_path(path).ok_or_else(|| {
        "No pude detectar Package\\Sinmai.exe en la ruta del juego. Si usas un acceso directo, vuelve a pulsar Importar y elige la carpeta.".into()
    })
}

#[tauri::command]
pub async fn majdata_inventory(app: tauri::AppHandle, game_path: String) -> Result<Inventory, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let package = resolve_package(&app, &game_path)?;
        inventory(&package)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn import_majdata(app: tauri::AppHandle, game_path: String) -> Result<ImportResult, String> {
    let activity = super::activity::APP_ACTIVITY
        .try_acquire()
        .ok_or_else(|| "Ya hay un juego o una importación en curso".to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        // The import must retain exclusive access for its full blocking lifetime,
        // even if Tauri drops the async command future.
        let _activity = activity;
        let package = resolve_package(&app, &game_path)?;
        run_import(&package)
    })
        .await
        .map_err(|error| error.to_string())?
}
