# Separate Game Editor and Audio Implementation Plan

> **For agentic workers:** Use superpowers:executing-plans to implement this plan task-by-task. Independent UI work may use superpowers:dispatching-parallel-agents.

**Goal:** Configurable game base volume, separate editor, tested standalone desktop executable including current user edits.

**Architecture:** Shared Rust audio settings, existing .NET endpoint bridge extended to a supervised launcher session, embedded at build time. UI uses existing Leptos signals and autosave; no external service.

**Tech Stack:** Rust, Tauri 2, Leptos, .NET Framework C#, existing CSS.

**Spec:** docs/superpowers/specs/2026-10-31-game-editor-audio-design.md

## Global Constraints

Preserve existing dirty checkout. Percent 0–100; Chunithm missing setting = 50, others = 100. Restore output; respect manual override. One desktop executable.

## Review Focus

Legacy helper mutex coordination; startup errors before audio readiness; session termination restores; missing/invalid persisted values; cabinet focus when entering/leaving editor.

### Task 1: Audio settings and lifecycle

- [ ] Test migration/defaults, bounds, serialization and endpoint session restore with fake volume.
- [ ] Add shared `src/game_audio.rs` AudioSettings and effective_audio; add optional Game.audio in frontend/backend.
- [ ] Extend helper session mode (stop/readiness files, parent liveness, native profile curves, configured base, existing mutex).
- [ ] Add embedded helper build and native `audio_session.rs` guard; start before game and finish after, including errors.
- [ ] Run helper/native tests.

### Task 2: Separate editor

- [ ] Refactor Settings/GameRow/GameOptions to compact rows plus separate editor with five sections, retaining all fields/tools.
- [ ] Add percent control, defaults and output-scope explanation. Keep autosave and controller navigation.
- [ ] Build WASM, test JS navigation and visually check portrait/landscape.

### Task 3: Verification and deployment

- [ ] Review combined changes; run helper, native, UI and JS suites.
- [ ] Build release with embedded UI/helper and static WebView loader; preserve other current edits.
- [ ] Back up prior desktop artifacts outside desktop; install one exe; verify hashes and actual unpackaged startup/config.

## Decisions and progress

Ruling: User's explicit instruction to include their other changes takes precedence over isolating a clean checkout. No commits of unrelated work.

Tasks 1–2 complete. Shared settings tests watched fail (missing Chunithm migration/bounds), then pass. Editor navigation regression watched fail, then pass. Final suites: native 99 passed / one live-Sonos test ignored, UI 34 passed, JS 25 passed, helper policy/endpoint/session and installed native-profile tests passed. WASM release built. Browser UI verified editing, reload persistence, reset to 50%, and editor navigation in normal/Noron views.

Independent review found shortcut/wrapper detection and generic-100 hardware compatibility issues; fixed and covered by real shortcut fixture, wrapper fixture and no-helper test. Reviewer reported no remaining blockers. Complex dynamically computed wrapper roots cannot be statically discovered; choose the game's original launch script to retain native headphone following in that case.

Real hardware session probe (no game launched): starting -8.130312 dB, configured 50% yielded -14.15091 dB, stop restored -8.130312 dB. Session readiness and stop/restore were verified on the actual output. Audible comparison in games remains a user check.

GNU WebView2 requires a loader DLL: single-file desktop packaging uses a .NET bootstrap embedding the native executable and loader, extracting integrity-checked versioned files into local application data. Bootstrap extraction/integrity/versioning tests pass.

Task 3 complete. Final native release and standalone builds passed. Installed `C:\Users\Lost\Desktop\rythmfunlauncher.exe`; desktop contains exactly one launcher artifact and no companion loader. Prior launcher, backups and desktop DLL archived under `C:\Users\Lost\Documents\RythmFun Backups\desktop-20261031-134036`. Started from an unpackaged CIM process and verified the running extracted native application's SHA256 equals the final release. Native UI loaded all five actual saved games (including MAIMAI MAGICAL), displayed the separate editor and Chunithm base 50%; existing phone controls present. Left the application open on Chunithm's Sound editor. No game launched. Listening calibration and a physical phone end-to-end test remain user checks; protocol/phone interaction tests passed automatically.
