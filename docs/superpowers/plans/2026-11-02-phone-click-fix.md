# Phone click polling fix

User can move the cursor in SDVX after elevation fix but mouse clicks have no effect. No UI or connection behavior changes requested.

Evidence: `remote_input.rs` sends mouse-down and mouse-up in a single SendInput call. Spice's `overlay/imgui/impl_spice.cpp:444-452,574-580` clears and polls button current-state each frame, using `get_async_primary_mouse` / `GetAsyncKeyState` high bit. A complete click between polls is invisible, unlike ordinary desktop message processing.

Fix: inject button-down, retain it for 80 ms, inject button-up, allow 40 ms released before acknowledging the command. This permits both edges to be observed at 30/60/120 fps, including back-to-back clicks. Always attempt release after injection errors; retry release from a guard on early return. Keep completed click commands serialized by the existing queue. The synchronous pulse cannot be cancelled by a WebSocket disconnect halfway through.

- [x] Failing regression: two clicks observed by frame-polling consumer at every frame offset; failed down/up injections leave no held button.
- [x] Implement timed native mouse pulse and release guard; retain movement, keyboard and text behavior.
- [x] Run native and Node suites, review, native release and standalone packaging/manifest verification.
- [x] Install desktop executable with backup; leave active game/launcher running for user acceptance test after restart.

## Evidence and verification

- RED: frame polling saw (0 presses, 0 releases) instead of (2,2); both injection-error release checks failed. GREEN: all three regressions now pass.
- Initial full suite: 109 passed, 1 failed, 1 ignored. The failure was the existing startup/persistence fixture trying to bind real cabinet port7421 while the user was running the updated launcher. Isolated the fixture through ControlState's internal bind port (default still7421 in production), using an unused test port across restarts. No live process was stopped.
- Final full native suite: 110 passed, 0 failed, 1 existing live-Sonos hardware test ignored. Node suite: 28 passed, 0 failed. No real clicks were injected by automated tests into the active game.
- Frontend and connection behavior unchanged; no new frontend build needed. Runtime accepts the same saved URL.

- Scoped independent review: no Critical/Important findings. Minor retained: test ephemeral-port discovery has a small allocation race; no production impact.
- Native release passed (4m32s). Standalone extraction/integrity and Windows activation/administrator manifests passed. Installed desktop SHA256 67D22B5FB48C2C8C50138BEB978B2EAADB84D847650B08EFE860DC045FEDBBAA; backup C:\Users\Lost\Documents\rythmfun-main\target\desktop-backups\rythmfunlauncher-before-click-fix-20261102-183952.exe.
- Active game and launcher left running; real SDVX click acceptance remains pending user restart/test. Existing phone bookmark unchanged.
