# Display recovery override

The user cannot reconnect the previous monitor and requested an explicit override.
Add Settings → Recuperación de pantalla → Usar monitor actual. Archive the pending
record before clearing it; the next normal launch captures the current monitor's
mode and still validates the requested game mode. This is a one-time override,
not a permanent bypass of display recovery or compatibility checks.

An automatic reset would discard recovery intent without the user's choice. A
permanent bypass would weaken subsequent crash recovery. An explicit Settings
action preserves the backup and keeps future recovery working normally.

Implementation (in this session):
1. Test record archival: exact bytes, repeated overrides without overwriting,
   absent record, and read failure preserving the original.
2. Implement durable, exclusive backup creation before removing the pending file.
3. Expose a Tauri command protected by the existing activity reservation; register
   it and its permission. Add the Settings button with busy and inline results.
4. Point the pending-recovery warning to Settings; document the override.
5. Run recovery regression tests, frontend compilation and native checks; build
   the standalone executable if the existing build tools are available.

Review focus: never overwrite prior backups, never remove a marker before backup
success, refuse while game/import is active, and retain normal mode validation.

Verification: three archive tests passed after initially failing for missing
behavior. `tools/test-native.ps1 -Offline -Filter display` passed all 21 selected
tests, including override-to-current-monitor validation and unchanged unresolved
recovery preservation. `trunk build --release --offline` passed using the cached
wasm-bindgen and wasm-opt tools. `git diff --check` passed.
Native release build (`custom-protocol`, offline) and standalone packaging passed;
standalone extraction, loader placement, integrity repair and versioned update
checks passed. Independent scoped code review reported no substantive findings.
Deliverable: `target/standalone/rythmfunlauncher.exe`.

Follow-up: expose pending recovery in the read-only display check and offer
“Forzar y abrir juego” directly in the existing launch confirmation. That choice
archives recovery inside the launch activity reservation, then uses the normal
launch flow. Cancel and Retry remain read-only. Normal Open is replaced in
keyboard/controller navigation by Force while recovery is pending; unsupported
display modes remain blocked. Test pending-state navigation in both directions,
busy/incompatible states, and retain the archive/display regression checks.
Follow-up checks: all four launch-dialog tests and 21 display tests pass. The
updated frontend release builds, including wrapping dialog buttons for narrow
windows. Independent review found no substantive issues in the new flow or IPC.
