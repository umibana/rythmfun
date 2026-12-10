# NDX auxiliary shortcuts

For this NoronDX in IO4 mode, verified physical reports (including report ID):

| Button | Raw IO4 bit (active high) | SDEZ configured input | Majdata General HID input |
| --- | --- | --- | --- |
| Down arrow | byte 29, `0x02` | Select 1P | P1 |
| Up arrow | byte 29, `0x40` | Service | P2 |
| Selection button | byte 30, `0x02` | Test | Test |

SDEZ/MAI now uses **up + down together** to close (release all auxiliaries first). It does not intercept inputs or modify song skipping; use the game's native skip. The three-button chord no longer requests quit in SDEZ. Majdata retains the behavior described below.

Majdata: release the down-arrow button after pressing it alone to skip the current song. Press all three together to close the game. Any second auxiliary cancels the pending skip. Held buttons do not repeat; startup, focus changes and scene transitions require released buttons before new shortcuts. A tap started outside a song cannot skip the next song. These positions were measured again with the explicit down/up/selection sequence.

In Majdata only, down-arrow's native action is reserved during songs, to prevent Majdata's P1 skip firing immediately on press. Outside songs it retains its normal function. The other two auxiliaries retain their native game functions, as requested; they may act while assembling the quit chord. Circle buttons, touch, LEDs and firmware are unchanged. Both adapters use each game's existing input state; they open no HID or serial handles.

SDEZ only observes raw auxiliary inputs and requests quit; it has no song or gameplay patches. Majdata uses native `TrackSkipTo`, restricted to `Running` after countdown (returns to Practice when appropriate). Closing calls Unity's `Application.Quit` when available, otherwise posts `WM_CLOSE` to this game's active window, preserving normal shutdown and the launcher's return flow. The fallback verifies process ownership before sending any message.

## Build

Run `powershell -ExecutionPolicy Bypass -File mods/ndx-shortcuts/build.ps1`. It runs gesture tests, adapter integration tests and validates Majdata's patch structure. No installation occurs during build.

Once installed, rebuilding requires `-OriginalMajdataAssembly` pointing to the backed-up, unmodified `Majdata-Assembly-CSharp.dll`. The patcher requires original SHA256 `A2B84C3BB1CE9F77094D183227FA83542DDA6AC1D4FBFDB80B51F364478C52E8` (Majdata 2.0.5, commit 209852a) and refuses other versions or already patched input. It expands short branches in edited methods and verifies exactly three adapter callbacks.

Majdata's mod compiles against its stripped Unity runtime libraries. Logging uses native MajDebug. This installation strips both public `Application.Quit` overloads, so its verified close path is `WM_CLOSE`. Tests cover gesture behavior, native skip dispatch, the `Quit(int)` variant and window ownership enforcement; another application's window is rejected.

## Install / restore

With both games closed:

- SDEZ: place `build/RythmFun.NdxShortcuts.Sdez.dll` in `Package/Mods`.
- Majdata: back up original `MajdataPlay_Data/Managed/Assembly-CSharp.dll` first. Copy `build/RythmFun.NdxShortcuts.Majdata.dll` and the patched `build/Assembly-CSharp.dll` into that Managed folder.

To restore, close the games, restore the original Majdata assembly, and remove the two shortcut DLLs. No settings, charts, cards or save data need changing.

Installation backup: `C:/Users/Lost/AppData/Local/RythmFun/backups/20261022-012757-before-ndx-shortcuts`.

Diagnostics: SDEZ `Package/RythmFun-NdxShortcuts.log`; Majdata `Logs/MajPlayRuntime.log`, tagged `[NDXShortcuts]`. `AUX 1/2/4` are individual inputs and `AUX 7` is all three together.

