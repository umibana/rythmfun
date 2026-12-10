# Chunithm FPS-drop investigation

User reports more drops during songs after Supernova installation. This was a read-only investigation; no game restart, effects changes or power-profile changes were performed.

## Confirmed

- `bin/launch.bat` still injects `chuni-performance.dll` alongside the existing mods. Launch script last changed October 9; DLL October 6; performance INI October 7.
- The installed performance DLL hash matches the stored reduced copy: `899AAB2714892B44B81E0545188767CE8AEA9C64AC34B816AF8EDB6DC2F99AC7`.
- `enabled=1`, `disableBloom=1`, `disableBlur=1`. Radial blur, DOF and FXAA remain at their pre-existing values of 0.
- Current session starting at tick1209111546 reports READY with those settings, zero hook errors and actual bloom2 suppression (e.g. observed300/suppressed300). The performance mod is functioning, not merely present on disk.
- Comparison of segatools against its pre-Supernova backup found only native IO4, slider and LED enable changes and removal of custom WINUSB chuniio DLL paths. Graphics settings and cabinet/refresh settings did not change.
- The render log contains genuine frame spikes, including roughly70.8ms and367.8ms in recent intervals, interspersed with stable means around8.333ms. The `over_budget` counter alone is not a dropped-frame count: its120Hz threshold counts small timing variations too.
- Both the original session and current sessions contain spikes. They are not controlled same-song comparisons, so aggregate session averages cannot establish a firmware regression.

## Unresolved

- Windows reports the active power scheme as GUID64a64f24-65b9-4b56-befd-5ec1eaced9b3, **Silent**. This was read after the user closed the game; it does not prove the operating mode while the song was running. Armoury Crate may have separate per-game behavior. The launcher code contains no power-profile switching.
- No compiler remained active during the final investigation. Prior background builds could affect earlier gameplay, but do not explain all subsequent observations.
- No device polling benchmark was run and no controller ports were opened for this investigation. Existing frame logs do not isolate controller, thermal, power, GPU or asset-streaming causes.

Next controlled check: verify Armoury Crate operating mode while the game is running, then compare the same song under a consistent Performance/Turbo mode and the existing effect settings. If drops persist, correlate frame spikes with actual gameplay and CPU/GPU/power telemetry before altering firmware or mods.
