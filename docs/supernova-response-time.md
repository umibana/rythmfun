# Supernova: skip and response time review

FN1 previously sent TEST directly to Chunithm in Supernova IO4 mode. RythmFun also generated the existing ChuniQOL track-skip event on release. The game's operator-menu action on press happened first. The prepared fix assigns FN1 to **1P bit 7 (not wired)** through the author's command 0x43 and teaches the launcher to recognize that bit. FN2 and the combined-button masks are preserved. A custom FN1 assignment is rejected rather than overwritten. The factory TEST mapping remains readable for compatibility.

The separate configuration helper runs only after game and launcher exit, backs up all 15 original setting bytes, verifies command checksums and readback, and saves the new mapping. No firmware build, USB-personality change or game restart is required by that command. Applying it and physically testing skip remain pending the end of the user's current game session.

## Timing found in code

| Path | Timing | Consequence |
| --- | --- | --- |
| Supernova automatic slider stream | 15 ms (`REPORT_PERIOD_MS` in upstream `src/io4_slider.c`) | Adds up to one reporting interval of sampling phase before transport. Individual REPORT/LED_REPORT commands can also request an immediate report; the period is not a universal 15 ms floor for every client. |
| Supernova IO4 air/function buttons | HID endpoint interval 8 ms (`src/io4.c`) | Nominal 125 Hz USB opportunity, plus Windows/game scheduling. |
| RythmFun interface | Native snapshot every 32 ms (`src/js/platform.js`) | Up to one additional interface polling interval in launcher navigation. This is not the game's note-input path. |
| RythmFun serial read | Timeout bounded at 50 ms | A timeout is not a measurement of added latency. Buffered data/driver read completion and scheduling determine the actual delay; do not simply add 50 ms to the input-latency estimate. |
| ChuniQOL skip | Triggered on FN1 release (`Fn1Tap`) | Includes the intentional duration of the user's press. Changing the signal removes TEST conflict; it does not change note timing. |

The launcher releases its slider serial handle before launching the game. During a game, it monitors the auxiliary buttons via IO4 HID; it does not relay the game's touch samples. The native arcade protocol removes the custom WINUSB chuniio DLL from the game path, but that alone proves neither lower input latency nor better judgement timing. Firmware report cadence, the game client's polling strategy, sensor scanning and configured input delay all matter. Existing render-frame logs near 8.33 ms indicate about 120 FPS, not controller-to-photon latency.

No hardware performance benchmark was run during the user's game. A reliable comparison needs the same touch/air stimulus and output measurement in both modes, with the same game, display mode, sensor thresholds and firmware delay. Source inspection can identify possible bottlenecks; it cannot provide that end-to-end measurement.

Sources: [firmware slider implementation](https://github.com/YttrisL/tasoller-plus-custom-firmware/blob/main/src/io4_slider.c), [IO4 implementation](https://github.com/YttrisL/tasoller-plus-custom-firmware/blob/main/src/io4.c), and [Microsoft COMMTIMEOUTS reference](https://learn.microsoft.com/en-us/windows/win32/api/winbase/ns-winbase-commtimeouts).
