# CHUNITHM skip and four completed songs implementation plan

**Goal:** Faster skip and a solo credit ending after four natural song completions; skips still advance native track numbering.

**Authorization:** User explicitly requests continued investigation through implementation without another design/plan handoff. This opts out of brainstorming questions. Implement in a separate mods/chunithm-practice directory; preserve all unrelated edits. No game restart or live patching of the running session.

**Architecture:** Extend the existing native-skip DLL while retaining its exported premium-input bridge and input policy. Separate native attempt count from a per-credit natural-completion count. Hook only validated functions/callers for credit termination and skip-scoped visual delays. Keep native cleanup, score processing and network operations. Native base remains 50% as restored in the preceding task.

**Tech:** C++17, existing MinHook, Zig 0.13.0, Capstone/PE static analysis, PowerShell installer.

## Tasks

- [x] Verify termination classification, credit reset and native counter limits using static analysis and recorded transitions.
- [x] Trace visual timer initialization/update and identify reductions scoped to an actively consumed native skip.
- [x] Add failing scenario tests: repeated skips, four completions, skip after a third completion, many attempts, early failure, stale flags/new credit, unsupported modes, duplicate observations, timeout and caller/object-scoped timing changes.
- [x] Implement pure credit policy and native adapters by extending the installed skip source in a new folder. Preserve callbacks and enable hooks only after signature and compatibility checks.
- [x] Build x86 DLL; pass scenario/native-adapter tests and incompatible-host smoke test. Revalidate all patch sites against the exact executable and inspect x86 calling conventions.
- [x] Review the final source and installation. Install with hash-checked backups after natural game exit if necessary. Document rollback, implemented behavior and limits of automatic validation.

## Evidence and decisions

The 03-11 capture shows immediate FN1 activation, ~3s PlayFinish, then ~13.5s results before entering the selector at17.094s. Native skip flags persist through results/selector until next PlayMusic initialization. Never count completion from selector flags. User's previous restriction that skips consume a slot is superseded by the current requested four natural completions.

Independent read-only research covers timers and credit/end reasons. Only the parent edits implementation and installer files.

## Implementation record — 04-11-2026

Implemented replacement escape DLL with the native all-notes predicate at BBAF10 return, excluding the TrackSkip flag and deduplicating by credit/music/attempt. End predicate is filtered to DF502A and normal-mode manager identity. Unknown session state falls back to the native result.

Two argument-only timer changes preserve native initialization and subsequent callbacks: callerD0342D with exact owned PlayFinish timer, 3000→150ms; callerCED6C1 with exact score timer,1000→100ms. Both integer return registers are forwarded by the hooks, following a final disassembly check that native initializers leave duration in EAX.

Native result storage BFB170 grows the vector to raw+1. Fixed-four-slot accesses identified in the audit are guarded by mode1 or belong to PlayNetBattle classes. No native attempt counter is rewritten.

Tests initially lacked assertions under Zig's optimized NDEBUG setting; corrected both test programs with explicit undef before cassert and reran successfully. Final tests also cover LastError/EDX:EAX passthrough and expired skip sessions. The incompatible-host smoke test rejects before any hooks. Static validation checks seven prologues and three callsites against exact game hash.

Independent review and follow-up review of return-register hardening found no important issues. Game was closed when deployment proceeded. Existing launcher and volume behavior preserved. Runtime measurements and natural-completion/new-credit behavior remain explicitly unverified in a live game; the logging remains installed for that validation.
