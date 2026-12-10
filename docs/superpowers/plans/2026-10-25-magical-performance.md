# Magical Performance Implementation Plan

> **For agentic workers:** Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Independent, reversible effect controls without changing resolution or adding FPS instrumentation.

**Architecture:** MelonLoader net35 mod and Harmony patches against the installed game. Track only decorative note-effect controllers created by TapCEffect/TouchEffect; snapshot particle settings once and restore from those snapshots. Configuration and effect decisions are independent of Unity for testing.

**Tech Stack:** C#, .NET Framework csc, MelonLoader 0.6.4, HarmonyX, Unity 2018.4.

**Spec:** ../specs/2026-10-25-magical-effects-design.md with user amendment: no FPS measurement; investigate additional effects and code efficiency.

## Global Constraints

- Preserve 2160×3840 resolution, render settings, audio, input and judgments.
- No FPS counter or performance telemetry.
- Original / Reduced / Off per decorative effect family; persistent F8 panel.
- Scope patches to tracked note effects. No global particle disabling.
- Preserve pooling/cleanup and original settings; defer changes while GameProcess is alive.
- No edits to existing mods, game assemblies or launch scripts.

## Review Focus

- Invalid configuration must fall back to original visuals.
- Repeated changes must restore the exact initial particle settings.
- Off must stop/clear simulation and leave native pool cleanup valid.
- New effects during a pending change must use the active, not pending, settings.
- Untracked scene, menu and note objects must never receive visual changes.

### Task 1: Config and policy

Files: src/EffectPolicy.cs, tests/PolicyTests.cs, build.ps1.
Interfaces: Settings.Parse/Serialize/Clone; Settings.GetLevel(Family); Policy.FamilyForIndex(int); Policy.ParticleLimit(int, Level).
- [x] Write tests for malformed input, master bypass, independent families, exact roundtrip and reduced limits; observe failure.
- [x] Implement and pass tests using real text config and pure policy.

### Task 2: Unity adapter and panel

Files: src/ParticleSnapshot.cs, src/MagicalPerformance.cs, tests/GameApiTests.cs.
Interfaces: snapshots Apply(Level)/Restore; mod owns tracked controllers and active/requested settings.
- [x] Verify actual method signatures and particle API via Cecil and pin native idle-update behavior.
- [x] Implement snapshots including burst counts, scoped Play suppression, and idle Update guard; no searches/allocations per note.
- [x] Add F8 panel, atomic settings save and pending changes across GameProcess.OnStart/OnRelease.
- [x] Compile against the actual installation; add tests for pure policy boundaries used by the adapter.

### Task 3: Review and reversible installation

Files: install.ps1, README.md.
- [x] Run the mod suite and API checks; obtain independent review and fix material issues.
- [x] Install only when Sinmai is closed, back up replaced files, verify hashes and source provenance.
- [x] Report compiled/installed separately from interactive gameplay validation.

## Execution ledger

User approved the independent-mod design, removed measurement, and requested further investigation. Proceed inline without another approval request. Worktree isolates pre-existing unrelated changes. No commits or pushes of the user's unrelated work.

Ruling: Only ship the additional idle-update guard now. FX_MotionEffects instantiates arbitrary animation prefabs and FX_ScreenPosWave changes shared UI materials; disabling them without tracing assets could hide meaningful UI. They are research findings, not safe targets for this version.

Task 1: complete — 50 policy checks pass.
Task 2: complete — actual game API checks and compilation pass; real MelonLoader startup applied hooks at 12:36:47.
Task 3: complete — independent review found no important/critical defects; installed hash verified; owned smoke session exited cleanly. F8 visual interaction and gameplay transitions remain user validation, not claimed tested.
