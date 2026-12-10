# Phone control follow-up

User request: phone input works on the desktop but not in SDVX; make LAN access reusable without repeated QR scans. Proceed directly as requested, preserving other uncommitted cabinet work.

Evidence: running launcher PID 7212 token elevated=0, running spice64 PID 18968 elevated=1. Spice overlay reads the OS cursor via GetCursorPos. Windows SendInput cannot inject into a higher-integrity application. Current standalone/native executables do not request elevation. Network implementation rotates both port and secret and forgets access on every restart.

Design supersedes the manual/temporary pairing requirements from 2026-10-31: fixed TCP port 7421; no pairing code on the user's private LAN; remember enabled/disabled state, default enabled, and start with the launcher. Retain private-client, local-host, exact-origin and bounded-input checks. Phone automatically reconnects when reopened, discards stale inputs, and can bookmark the ordinary URL. QR remains optional.

The native executable and desktop bootstrap must both request administrator through Windows manifests so the app cannot silently start with insufficient permissions. This can prompt UAC when launched directly. Existing running game/launcher are left untouched for the user to restart.

- [x] Regression tests: compiled executable manifests; connection without code; stable port, persisted off/on, reload/reconnect without secret, stop disconnects, foreign origins denied.
- [x] Implement startup manifests and enforce them in standalone packaging verification.
- [x] Refactor server lifecycle/preferences and update phone/launcher UI.
- [x] Run native/Node suites, frontend/native release build, package standalone, verify embedded manifests.
- [x] Independent scoped review; install desktop update with backup; report acceptance test still needed in SDVX.

## Execution evidence

- Probed the running processes with GetTokenInformation(TokenElevation): launcher 7212 elevated=0, spice64 18968 elevated=1. Existing Windows task `RythmFun - Inicio elevado` still uses HighestAvailable and the native release path; autostart registry preference remains false.
- RED: compiled native manifest verification failed (no requireAdministrator). RED: bookmarked-URL server regression timed out waiting for ready without a token. RED: all three phone reconnect tests failed because the ordinary URL did not open a socket.
- GREEN: no-code socket ready/heartbeat, fixed7421, saved off/on preference across restarts, denied foreign Host/Origin, one controller, invalid input and socket termination all pass.
- A collision fixture initially bound only 127.0.0.1, while the server binds 0.0.0.0. Windows permits those overlapping binds for the same user; corrected the fixture to occupy the same wildcard endpoint. No production workaround was added.
- Final native suite: 107 passed, 0 failed, 1 existing live Sonos hardware test ignored. Final Node suite: 28 passed, 0 failed. Frontend release build succeeded.
- No active game/launcher was restarted or terminated. No firewall or router rules changed. The existing dirty working tree is retained without commits.

- Native release build passed (7m02s); standalone extraction/integrity tests passed. Windows CreateActCtx accepted both built executable manifests; embedded requireAdministrator, uiAccess=false and Common Controls v6 verified in native, bootstrap and installed desktop executable.
- The generated native RT_MANIFEST has leading whitespace accepted by Windows; the verification script normalizes this for XmlDocument only after testing the real Windows activation parser.
- Independent scoped review found no Critical/Important issues. Minor retained: startup binding/preference errors are logged; manual Activate displays them in Settings.
- Installed desktop standalone SHA256 A7B989CEA28D3EEA1CF25FBF5E958A431FBF3BF7B7B475A396A9166E440DC988. Backup: C:\Users\Lost\Documents\rythmfun-main\target\desktop-backups\rythmfunlauncher-before-phone-fix-20261102-182421.exe. Current SDVX and launcher processes left untouched; real input acceptance remains a user test after restart.
