# Phone Control Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** Use a phone browser as the cabinet's mouse and keyboard.

**Architecture:** A manually enabled Rust HTTP/WebSocket server owns a temporary pairing token and serializes input through Windows SendInput. Leptos settings expose local links and locally generated QR codes; the mobile page is embedded in the executable.

**Tech Stack:** Rust, Tauri, Leptos, Axum/Tokio, qrcode, JavaScript.

**Spec:** `docs/superpowers/specs/2026-10-31-phone-control-design.md`

## Global Constraints

- Preserve existing uncommitted changes; work in this checkout so current cabinet integrations remain available. Do not commit unrelated work.
- Manual activation; do not modify firewall or router rules automatically.
- Local network only, random session secret, no held keyboard or mouse buttons.
- No video streaming. Windows/game compatibility is a user acceptance test.

## Review Focus

- Invalid authentication/origin must never reach Windows input.
- Stop/restart must close existing sockets and invalidate the old secret.
- Oversized or malformed input must be rejected before injection.
- Multi-touch transitions must not produce accidental clicks.
- Connection loss must discard queued actions and display a recoverable error.

### Task 1: Server and Windows input

Files: `src-tauri/src/remote_control.rs`, `src-tauri/src/remote_input.rs`, `src-tauri/Cargo.toml`, `src-tauri/src/lib.rs`, `src-tauri/permissions/launcher.toml`.

Interfaces: `remote_control_status`, `remote_control_start`, `remote_control_stop` return a serializable status with enabled flag and pairing links. `InputCommand` validates before `remote_input::send`.

- [x] Add failing tests for authentication/origin, malformed commands and network lifecycle.
- [x] Implement local server, bounded messages, one controller, token generation and shutdown.
- [x] Implement relative mouse, atomic clicks/keys and Unicode text using SendInput.
- [x] Run native tests with `tools/test-native.ps1`.

### Task 2: Mobile touchpad and launcher settings

Files: `src-tauri/src/remote/index.html`, `src-tauri/src/remote/control.mjs`, `src-tauri/src/remote/gestures.mjs`, `tests/remote-control.test.mjs`, `src/remote_control.rs`, `src/backend.rs`, `src/main.rs`, `src/app.rs`, `styles.css`, `README.md`.

- [x] Add failing gesture/transport tests: tap, move, two-finger scroll, cancellation, disconnect/queue failure.
- [x] Implement mobile page, serial input delivery, explicit text sending and reconnect.
- [x] Add settings component with activation, stop, QR and link per interface, status/errors.
- [x] Run Node tests, native suite, frontend build and release executable build.
- [x] Review final diff and record verification, then provide runnable artifact and test instructions.

## Execution ledger

- Ruling: execute directly, as requested by the user; no additional approval round. Work in the dirty checkout because the existing cabinet integrations are needed for this feature.

- Native RED: four expected failures for unimplemented origin/authentication/local-peer checks and input decoding. GREEN: all remote tests pass, including real HTTP/WebSocket lifecycle tests.
- Mobile RED: five expected missing-behavior failures; GREEN: gesture and serial queue tests pass. Review reproduced fractional movement loss (0 versus expected 25 pixels); accumulator fix passes its regression test.
- Final native suite: 88 passed, 0 failed, 1 existing live-Sonos hardware test ignored. Final Node suite: 24 passed, 0 failed.
- Frontend: release build succeeded. Visual inspection at 390×844 confirmed the page fits a phone viewport; real phone and SDVX interaction remain user acceptance tests.
- Independent scoped review: no Critical/Important findings. Remaining minor tradeoffs: a page reload requires rescanning the QR (secret is memory-only); explicitly sent text is cleared immediately, so a network failure may require retyping it.
- Final scope: preserve this checkout's changes without committing or changing branch. Do not alter firewall rules or restart active games.
- Final release rebuild succeeded (2m22s). Verified the executable contains the corrected fractional-motion implementation and explicit WebSocket CSP allowance.
- Installed C:/Users/Lost/Desktop/rythmfunlauncher.exe; SHA256 FE121E32582C3DD8FFEFDFBE39946296C24391C1CFEFBB2ABE89565863A4A7DB. Previous binary preserved as rythmfunlauncher.exe.before-phone-control-20261031-131218. Running launcher was left open; user must restart using their usual elevated shortcut.
