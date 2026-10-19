# Rythm Fun

Game launcher (Tauri 2 + Leptos) for rhythm-game cabinets. It runs `.bat`/`.lnk` games and is navigable with four inputs.

## Development

- Browser: `trunk serve`, then open http://localhost:1420. Games are stored in `localStorage` and launching only logs to the console.
- Desktop: `cargo tauri dev` / `cargo tauri build`.
- Standalone executable: `trunk build --release`, then `cargo build -p rythmfunlauncher --features custom-protocol`. This embeds the interface and needs no local server.
- Native unit tests on Windows: `powershell -File tools/test-native.ps1` (or `pwsh -File tools/test-native.ps1`). This supplies the Common Controls v6 manifest needed by the Tauri library test harness. Add `-Offline` when dependencies are cached.

## Controls

- TASOLLER slider: move left/right, confirm, and exit menus.
- FN1 + FN2: close the game.

In portrait windows, games form a vertical cover flow: the selected game stays centered and neighboring covers fade above and below. Use Up/Down on the keyboard or gamepad to browse; Left/Right and TASOLLER inputs still work. Landscape keeps the horizontal carousel. Reduced-motion preferences disable the transitions.

## Launching (Windows)

Pressing a game runs, in order:

1. Writes the active card to the game's card file
2. Runs the "before" script and waits for it.
3. Changes the primary display (resolution, Hz, rotation) if the game has one set. The change is not saved to the registry, so a reboot always undoes it; a crash is undone on the next launcher start.
4. Starts the `.bat`/`.lnk`/`.exe` inside a Job Object and waits until every process it spawned exits.
5. Restores the display, then runs the "after" script.

The launcher stays always-on-top except while a game runs. Release builds register themselves to start with Windows.
Processes that elevate through UAC leave the Job Object (the launcher would think the game ended): run the launcher as admin if games need it.

## Data

Games are saved as `games.json` and cards as `cards.json` in the Tauri app config dir (e.g. `%APPDATA%\<app identifier>` on Windows).

Settings lets you choose separate portrait (ideally 9:16) and landscape (16:9) wallpapers. The background follows the window orientation automatically and uses the original wallpaper as a fallback when that orientation has no image. Each image can be removed independently. Native images are stored in `wallpaper-portrait.txt`, `wallpaper-landscape.txt`, and the existing `wallpaper.txt`; browser development uses corresponding localStorage keys. Wallpapers fill the screen with a centered crop and a subtle 2px blur; game cards have 95% opacity.

For a configured maimai installation, open the game's **Opciones → Charts de
maimai (majdata)**. Copy chart ZIPs directly into `Package/majdata`, close the
game, then choose **Importar majdata**. **Actualizar lista** shows the custom
songs installed in `options/C001` and their enabled difficulties. Import results
include a report and a collapsible log. Shortcut paths prompt for the game
folder. The native import needs the prepared Python/MaiChartManager tools beside
the game; see [importer setup and usage](tools/majdata-import/README.md).

The prepared game's `start.bat` also checks the persistent artwork cache before
Sinmai starts, including launches from Rythm Fun. Covers (512×512) and thumbnails
(128×128) are generated only for new/changed images or missing/damaged outputs;
the game reuses decoded textures during the session. Original images are kept.

## Cuenta de maimai DX NET

En **Settings → Opciones** del juego de maimai, abre **Cuenta de maimai DX NET**.
Elige perfil completo o solo scores y pulsa **Abrir maimai DX NET**. Para el perfil
completo, selecciona una exportación AquaDX de base de la misma cuenta. Inicia sesión
en la ventana propia de RythmFun y pulsa **Extraer cuenta**; la sesión de NET se
conserva en el almacenamiento de esa ventana para futuras extracciones.

Al terminar, RythmFun muestra los récords, rating, inventario e historial obtenido.
Revisa los datos y pulsa **Guardar perfil e informe** o **Guardar scores e informe**. Los archivos se generan
localmente y no se suben automáticamente a AquaDX. El perfil completo conserva los
campos de la base que NET no muestra. Solo scores usa el contrato incremental y
no reemplaza el perfil del servidor. Las canciones/objetos sin ID local inequívoco
quedan en el informe. El historial está limitado a las últimas 50 partidas de NET;
B35/B15, mapas y rangos internos no se reconstruyen.

La aplicación incluye los lectores y conversores: esta función no requiere Node
ni Python. La ventana remota solo tiene permiso para entregar la captura de una
sesión activa; el acceso al catálogo local, la conversión y los diálogos de archivos
permanecen en el launcher. Las herramientas independientes y pruebas están en
[tools/maimai-export](tools/maimai-export/README.md).

## Sounds

UI sounds are generated with Foley (`@foleyjs/core`) (MIT), vendored in `src/vendor`.
