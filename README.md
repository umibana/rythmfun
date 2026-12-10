# Rythm Fun

Game launcher (Tauri 2 + Leptos) for rhythm-game cabinets. It runs `.bat`/`.lnk` games and is navigable with four inputs.

Confirmed NDX/ADX game launches automatically close `Noron.exe` and wait for it to exit, releasing the touch (COM3) and LED (COM21) ports. This also applies to games without a controller association when NDX is connected. Other controller associations leave Noron alone. The launcher requests a normal close, then terminates Noron if it does not exit within two seconds; a failure stops the game launch with an error. Cancelling or retrying the launch confirmation does not close Noron.

[NDX game shortcut mods](mods/ndx-shortcuts/README.md) provide up + down quit in SDEZ/MAI with native song skipping unchanged; Majdata retains three-auxiliary-button quit and down-arrow song skip.

## Development

Game settings now use a compact list with **Configurar** opening a separate editor: General, Pantalla, Sonido, Controlador and Avanzado. Edits save automatically. **Sonido → Volumen base** sets 0–100% amplitude relative to the Windows volume at launch; existing Chunithm entries default to 50%, other games to 100%. The launcher applies the base before launch and restores owned output volume when the game finishes, including forced game close. Manual Windows changes take priority. This temporarily affects the whole default audio output. Chunithm and SDVX retain their native headphone controls through the embedded bridge; maimai keeps AquaMai VolumeSync. Generic games at 100% do not require audio hardware control.

For a single desktop executable, build the native release and then run `powershell -ExecutionPolicy Bypass -File tools/build-standalone.ps1`. The result is `target/standalone/rythmfunlauncher.exe`; it embeds the native launcher and WebView loader, extracting verified, versioned files under local application data rather than beside the desktop executable. The audio helper is compiled and embedded automatically by the native build. Build requirements include the Windows .NET Framework C# compiler.

- Browser: `trunk serve`, then open http://localhost:1420. Games are stored in `localStorage` and launching only logs to the console.
- Desktop: `cargo tauri dev` / `cargo tauri build`.
- Standalone executable: `trunk build --release`, then `cargo build -p rythmfunlauncher --features custom-protocol`. This embeds the interface and needs no local server.
- Native unit tests on Windows: `powershell -File tools/test-native.ps1` (or `pwsh -File tools/test-native.ps1`). This supplies the Common Controls v6 manifest needed by the Tauri library test harness. Add `-Offline` when dependencies are cached.

When testing from the Microsoft Store/MSIX version of Codex, child processes can
inherit package identity. Windows then redirects AppData reads and writes into
Codex's `LocalCache`, even though the displayed path still says AppData/Roaming.
Launching the same executable from Explorer reads the user's real configuration
instead. Different games, artwork or forced NDX preferences can therefore appear
without any executable difference. Do not edit the redirected files to repair a
desktop installation. Back up and inspect the configuration from an unpackaged
process, and test the desktop executable in that same context. For example,
PowerShell's `Invoke-CimMethod -ClassName Win32_Process -MethodName Create` can
launch it outside the calling package; ordinary `Start-Process` inherits the
problematic context. Keep browser `localStorage` separate from desktop data.

## Controls

### Control desde el teléfono

El control se inicia automáticamente con el launcher. Abre **http://IP-DEL-GABINETE:7421/** en el teléfono y guarda la página en favoritos; no necesita código ni escanear de nuevo al reiniciar. En **Settings → Sistema → Control desde el teléfono** aparecen el enlace y un QR opcional. El gabinete y el teléfono deben estar en la misma red local; el gabinete puede usar Ethernet y el teléfono Wi-Fi. Si aparecen varias direcciones, elige la que corresponda a esa red. No requiere instalar una aplicación en el teléfono ni tener Internet.

La página funciona como touchpad: deslizar mueve el cursor, tocar hace clic y dos dedos desplazan. Incluye clic derecho, Enter, Esc, Tab, borrar y flechas. Para escribir, haz clic primero en el campo de destino del juego, escribe en el teléfono y pulsa **Enviar texto**. El texto se envía como Unicode; su aceptación depende del juego.

El control permanece activo al abrir un juego. **Desactivar control** cierra la conexión y guarda esa elección para el siguiente inicio; **Activar control** mantiene la misma dirección. Solo se admite un teléfono conectado. Al regresar a la página o recuperar la red se reconecta automáticamente, sin repetir las entradas pendientes. El puerto siempre es 7421: si la IP del gabinete cambia, usa su nueva dirección o una reserva DHCP del router. Las direcciones se actualizan sin reiniciar el servidor.

Si no conecta, comprueba que no uses una red de invitados que aísle dispositivos y que el firewall permita conexiones entrantes al ejecutable del launcher en tu red privada. No se cambian reglas de firewall automáticamente. El acceso dentro de esa red no lleva contraseña; se siguen validando la IP del cliente, el destino local y el origen del navegador. Tanto el ejecutable nativo como el del escritorio solicitan permisos de administrador para poder enviar entradas a juegos elevados como SDVX; al abrir directamente puede aparecer UAC una vez al arrancar. El inicio automático elevado del gabinete sigue usando su tarea de Windows. La función requiere Windows y actúa sobre la ventana que tenga el foco.

- TASOLLER slider: move left/right, confirm, and exit menus.
- FN1 + FN2: close the game.

Supernova firmware in IO4 mode is supported. The launcher identifies it from
USB parent metadata as TASOLLER PLUS, keeping the landscape 120 Hz profile and
the existing controller association. It reads slider pressures through the
controller's serial interface and releases that interface before launching a
game. FN1 uses the unwired 1P bit 7 signal for song skip; FN2 keeps SERVICE and
FN1 + FN2 keeps the close-game combo. The factory TEST mapping is also readable,
but sends the game to its operator menu and therefore conflicts with song skip.
The explicit one-time `tools/set-supernova-skip.ps1` setup tool backs up the
button masks and changes only the factory FN1 assignment, with the game and
launcher closed. Routine launcher input never writes those settings.
With LED board emulation enabled, this cabinet's Chunithm SP configuration uses
COM1 for the slider, COM20 for the left LED board, and COM21 for the right, with
`[io4] enable=0`, `[slider] enable=0`, `[led15093] enable=0` and the old custom
WINUSB chuniio DLL paths disabled. Disconnect the Toolkit before starting a game.
- **Cerrar juego** stays available in the launcher while a game starts or runs.
  It asks for confirmation, terminates only that game's process tree, then restores
  the launcher and display. Cancel keeps the game running.

On this cabinet, the desktop shortcut starts the existing Windows task
`RythmFun - Inicio elevado`. This gives the launcher and its games the configured
elevated token without a new UAC prompt. Starting the executable directly does
not use that task; Spice may then request elevation separately.

NoronDX in **IO4 mode** is also read natively on Windows, alongside TASOLLER.
Its launcher ring buttons use **8 = previous, 1 = next, 4 = confirm, 5 = back**.
The two arrows sit together at the top; back sits immediately left of confirm at the bottom.
Buttons 2, 3, 6 and 7 are unassigned in the launcher, with no duplicated guides
or dedicated music shortcuts. These assignments do not change game controls.
Release the buttons between actions. Settings shows the eight switches live and
offers NoronDX as a game's preferred controller. In Settings, previous/next
move focus and confirm activates the control; on a numeric slider, confirm
enters editing, previous/next adjusts, and confirm/back finishes editing.
RythmFun closes its IO4 handles before launching a game and reconnects afterward.
It does not update firmware, configure the controller, or open its serial ports.

**Settings → Sistema → Encuadre de pantalla** defaults to automatic: detecting
NoronDX enters fullscreen and fits the launcher to its visible circular area.
The reference is SDEZ's 1080×1920 single-player frame, with the main area centered
at (540, 1380), and Majdata's 1042-unit inner ring. Resizing preserves that center.
Size, horizontal centering and vertical position can be calibrated with an
alignment guide; **Restablecer encuadre de SDEZ** restores the reference.
**F8** switches to an explicit normal/NoronDX view; select Automatic to restore
device detection. Fullscreen is applied on activation, so **F11** can still exit it.
Physical controller presence is sampled independently of the paused input readers,
using USB interface metadata without opening game input or serial handles. Swapping
from NDX to TASOLLER therefore releases the automatic circular layout even while
a game is active. Windows display-mode changes still wait until the launcher is idle.
The viewport, dialogs and button hints remain inside the visible circle.
IO4 input works in either view; the browser preview cannot read IO4 natively.

In NoronDX mode, the **1080×450 submonitor** at the top of Majdata's reference
frame holds Home/Settings, Santiago de Chile's clock/date and its current weather.
The circular area keeps the games, settings and launch confirmations. The top
rectangle stays fixed when calibrating the ring. Time uses `America/Santiago`,
including daylight-saving changes. Weather comes from [Open-Meteo](https://open-meteo.com/),
refreshes every 15 minutes and is cached locally. A connection failure can show
a clearly marked previous observation for up to six hours; without usable data,
the panel shows that weather is unavailable. Normal mode keeps its compact bar.

The NDX upper screen's free lower band (reference y=370–590, above the cabinet lip) shows Sonos now-playing metadata, artwork and available
previous/pause/resume/next controls, group volume down/up in 5-point steps,
and independent group mute/unmute. Volume stays between 0 and 100; mute preserves
the volume level. Your phone continues sending Apple Music through
AirPlay directly to Sonos; the launcher does not receive or reroute audio.
**Settings → Sistema → Música · Sonos** selects a room/group or follows the first
playing group automatically. Use **Buscar Sonos** to rediscover; if multicast is
blocked, enter any speaker's local IPv4 address. Successfully discovered group
addresses are cached in `sonos-devices.json` in the app configuration directory,
so subsequent starts can reconnect without multicast. Room/seed preferences are
kept in the launcher's web storage. Metadata refreshes every five seconds while
NDX mode is active. Unsupported controls remain disabled. Music controls are
disabled during a game. Bars are a decorative playback animation, not an audio
spectrum; reduced-motion preferences stop the animation. Weather attribution is
available in Settings. Ring guides use raised action symbols without numbers;
physical input mappings remain the same.

In NDX mode, **back** opens the upper toolbar. Previous/next moves focus through
Home, Settings, fullscreen and the available Sonos controls; confirm activates
the highlighted control, and back returns to the current content. Disabled
music controls are skipped. The duplicated lower action legend is hidden and
the game cards use the reclaimed space.

An optional read-only native diagnostic is available as the ignored test
`sonos::tests::live_sonos_snapshot`: set `SONOS_SEED` to a speaker's local IPv4
address and run the manifest-enabled native test executable with
`--ignored --nocapture sonos::tests::live_sonos_snapshot`. `SONOS_CACHE` optionally
sets a cache file to initialize. This test never changes playback or grouping.

Every game launch requires confirmation. The dialog starts on **Cancelar**;
choose **Abrir juego** explicitly to launch. When the connected controller is
associated with another game, the same dialog also explains the mismatch.
The confirmation shows the game's requested resolution, refresh rate, orientation
and the monitor currently containing RythmFun. **Reintentar** re-detects that monitor
and asks Windows to validate the mode without applying it or opening the game.
If the mode is unavailable, connect the game's monitor and retry; **Abrir juego**
stays disabled until validation succeeds. Controller navigation visits Cancelar,
Reintentar and Abrir juego, skipping disabled choices.

Windows also selects a display setup from the detected controller, on the monitor
containing RythmFun: **NDX/ADX IO4 → 1080×1920 at 60 Hz, portrait flipped (270°)**;
**TASOLLER → 1920×1080 at 120 Hz, landscape (0°)**. IO4 takes priority when both
are connected. A mode is tested with Windows before applying it; unsupported
modes appear in the controller status in Settings. Changes happen on connection
or monitor changes, not on every input poll. Disconnecting leaves the current
mode in place. An explicit per-game display setting takes priority over the
detected controller profile. Game modes apply to the launcher's current monitor,
and its exact previous mode is restored after the game and post script. They change only
the Windows display mode, not controller firmware, and are not saved to the
Windows display registry.
If a selected profile is unsupported, launching reports the mode error instead
of silently falling back to the game's saved resolution or orientation.

In portrait windows, games form a vertical cover flow: the selected game stays centered and neighboring covers fade above and below. Use Up/Down on the keyboard or gamepad to browse; Left/Right and TASOLLER inputs still work. Landscape keeps the horizontal carousel. Reduced-motion preferences disable the transitions.

## Launching (Windows)

Pressing a game runs, in order:

1. Writes the active card to the game's card file
2. Runs the "before" script and waits for it.
3. Applies the game's display mode, or the detected controller profile when the game has none, to the monitor containing the launcher. Its previous mode is recorded for normal restoration and crash recovery.
4. Starts the `.bat`/`.lnk`/`.exe` inside a Job Object and waits until every process it spawned exits.
5. Runs the "after" script, then restores that monitor's previous display mode.

The launcher stays always-on-top except while a game runs. Release builds register themselves to start with Windows.
Processes that elevate through UAC leave the Job Object (the launcher would think the game ended): run the launcher as admin if games need it.

If display recovery is pending and the previous monitor is unavailable, the
launch confirmation offers **Forzar y abrir juego**. This archives the old record
and opens the game in one action, without visiting Settings. It is accessible
with keyboard and controller navigation. The same recovery reset remains available
at **Settings → Recuperación de pantalla → Usar monitor actual**. Either action archives the
pending record as `display-changed.overridden-N.bak` in the app config directory,
then clears it. The next launch saves the current monitor's mode for normal
restoration. Game display compatibility checks still apply. This action is refused
while a game or import is active and never overwrites earlier recovery backups.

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
