# CHUNITHM retry capture implementation plan

> **For agentic workers:** Execute inline; the user authorized preparing automatic capture for their next game session.

**Goal:** Leave automatic diagnostic capture ready for the next ordinary game launch.

**Architecture:** Reuse the existing state-callback probe in a separate diagnostic DLL, adding the exact installed executable profile, per-process capture naming and read-only completion snapshots. Preserve gameplay calls, return values and LastError. Add only this DLL to the existing launch command, with a dated backup.

**Tech Stack:** Existing C++17 / MinHook probe, Zig 0.13.0, PowerShell.

**Spec:** `docs/chunithm-retry-skip-investigation-2026-11-03.md`; current user instruction authorizes capture preparation, not gameplay changes.

## Constraints and review focus

- Current game is running: do not stop, restart, inject into, or alter that process.
- Keep existing launcher changes and all existing mods. Work in a new `mods/chunithm-retry-capture` directory; no branch changes amid unrelated edits.
- Reject unknown executable hashes or hook prologues. No retry, animation or credit-count patches.
- Unique capture per process; bounded event queue and output; report losses/refusals explicitly.
- Snapshots are observations, not a proven full-song classification. Do not label a skip as a completed song.
- Prove rejection on an unsupported test host; validate DLL architecture and hook prologues from the real executable on disk. Actual gameplay capture remains pending the next launch.

## Tasks

- [x] Adapt probe and build script; add per-session UTC/PID logs, state transitions and read-only completion/track/headphone snapshots. Keep logging on the worker thread.
- [x] Build diagnostic DLL. Run unsupported-host smoke test, validate x86 PE and installed hook sites. Review detour transparency and failure handling.
- [x] Back up launch.bat, install the new DLL and append one injection argument for next launch. Verify exact file hashes and minimal launcher diff. Document capture paths, session instructions and rollback.

## Execution record

The user approved preparing the capture by saying “Empieza dejando todo listo”. This narrows the implementation to observation. No worktree or changes to unrelated files are needed for the new directory. No game session is started as verification.

User steering added audio inspection and then explicitly chose 25% base. Actual launcher config was accessed through an unpackaged process because this session's AppData view contains a stale four-game copy. Real config has five games. Native PowerShell JSON round-tripping introduced an invalid array wrapper during the first write; restored the preserved original snapshot and used JavaScriptSerializer with shape validation before writing. Final native readback confirms five games and CHUNITHM audio.base_percent=25. Launcher UI input was unavailable because the launcher has higher Windows integrity; its already-running instance must be reopened to reload the saved setting.

The standalone helper now uses quarter-amplitude CHUNITHM gain; launcher session conversion still returns the full native curve and uses its explicit configured base once. Profile test observed failure at the old half-amplitude behavior, then all policy/endpoint/session/profile checks passed. Only CHUNITHM's standalone helper was installed, with backup and hash readback. Logs from the prior gameplay showed manual Windows volume adjustment suspending native following; the next game session resets that policy.

Diagnostic verification: unsupported-host hash rejection, x86 DLL header, on-disk game hash and callback/getter prologues all passed. State probe preserves original calls/results and LastError, bounds its queue/output, and writes on a worker thread. Runtime capture remains pending user gameplay. Reports are in mods/chunithm-retry-capture/build/.
