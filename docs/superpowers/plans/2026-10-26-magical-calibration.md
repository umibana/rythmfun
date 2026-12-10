# Magical calibration implementation plan

> **For agentic workers:** Use superpowers:executing-plans inline. Steps use checkbox tracking.

**Goal:** Ten-beat calibration screen only in MAGICAL, preserving native timing and IO4.
**Architecture:** Standalone MelonLoader mod freezes song selection while open. ACB/AWB beat track uses the native music player and start sequence; native note timer and buffered gameplay button edges feed native judgment adjustment and a pure result model.
**Tech Stack:** C# / .NET net35-compatible sources, Unity 2018, Harmony, Mono.Cecil, MaiChartManager CLI.
**Spec:** docs/superpowers/specs/2026-10-26-magical-calibration-design.md

## Global constraints
Only MAGICAL. 4 warmup beats + 10 measured at 100 BPM. F9 in selection. Signed ms, missing hits excluded, final average and valid count. No saved score or offset mutations. Preserve exclusive audio. Use native A/B functions, music pipeline and input buffer; no claims of hardware latency or subframe precision.

## Review focus
- Held buttons, extra hits and omitted beats must not distort average.
- Focus/process changes must stop owned audio/timer and release selection.
- Close/repeat must not trigger native selection from lingering button inputs.
- Actual game native APIs/start delay/offset sign must match assumptions.
- Missing or invalid audio must fail visibly and never fabricate a result.

### Task 1: Result model and timing contract
Create mods/magical-calibration/src/CalibrationSession.cs and tests/PolicyTests.cs.
Interface: CalibrationSession.Record(double timelineMs, double judgedMs), Complete(double timelineMs), Values[10], Average, Count; pure TimingContract for beat timing, conversion and suggested B.
- [x] Write failing tests for beat association, ± sign, duplicate hits, omissions, completion, warmup and B conversion.
- [x] Run compiler/tests to establish RED, implement, verify GREEN.

### Task 2: Native adapter, audio and panel
Create src/MagicalCalibration.cs, tests/GameApiTests.cs, tools/GenerateBeat.cs, build.ps1, install.ps1, README.md.
Interface consumes CalibrationSession and TimingContract; exports Melon entrypoint and Harmony callbacks.
- [x] Write game API tests pinning native MusicPrepareForFileName/StartMusic, 91 ms wait, note clock and A/B formula, InGameButtonDown and TapNote use, expected mod native calls and forbidden APIs.
- [x] Generate 48kHz PCM beat WAV, convert through installed MCM to ACB/AWB without padding. Inspect/decode timing if tools permit.
- [x] Implement only-selection F9 panel with 10 results, native audio/timing/input, cancel/drain/restore, no score/offset writes. Validate APIs before patches.
- [x] Compile actual mod and run policy/native contract tests.
- [x] Fresh reviewer audits timing transfer and lifecycle; fix material issues and rerun affected checks.

### Task 3: Installation and verification
- [x] Install only in closed MAGICAL, back up replaced artifacts; verify hashes.
- [x] Smoke-load owned game session if practical, inspect Melon log; never claim interactive/physical validation from compilation alone.
- [x] Copy new deliverables and documentation to user's working folder; report F9 usage, transfer semantics and remaining physical validation.

## Ledger
User approved implementation and clarified native delay equivalence. Native inline work; new standalone files in isolated managed worktree to avoid touching unrelated dirty launcher changes. No commits/pushes needed to deliver local mod. Native adapter depends on result model; reviewed matching double timeline units. Existing mods remain unchanged.

Task 1: complete — model checks pass. Task 2: complete — native adapter built, audio checked, review found no confirmed important/critical defects. Added transition cancellation guards and only-stable-song-list opening. Task 3: complete for installation/source delivery/startup verification; physical panel/gameplay validation remains pending and is explicitly reported. No unrelated files or game preferences changed by the mod.
