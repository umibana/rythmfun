# Chunithm and SDVX headphone volume implementation plan

User authorized continuing both integrations; live listening tests are deferred to the user. Work inline in a new, self-contained `mods/headphone-volume` directory to preserve the existing dirty checkout.

Goal: mirror the native headphone setting onto the PC headphone endpoint without multimedia keys or Windows OSD, preserving the existing audio modes.

Architecture: a hidden .NET Framework helper launched by each existing game script reads only the exact supported game's volume memory. Hash verification gates all memory access. Native Core Audio endpoint dB control uses the starting Windows volume as a ceiling, restores it on exit/error, and yields to manual Windows volume changes. One cross-game mutex prevents competing bridges. No game executable, driver, firmware or audio buffers are modified.

Profiles: CHUNITHM Mate's global HeadphoneVolume AISAC float at preferred VA 0x1c1cb18 (RVA 0x181cb18), mapped through its installed 61-row headphone table; SDVX NABLA's clamped native headphone byte at RVA 0xb932a6, mapped through its 31-entry attenuation table. Only exact binary hashes discovered locally are supported. The default multimedia endpoint currently supports hardware volume (mask 3), required for exclusive audio.

- [x] Test native level conversion, invalid input, startup ceiling, ownership/restore policy.
- [x] Implement read-only profile detection and endpoint lifecycle; build helper and run tests.
- [x] Verify memory operands and tables against the installed binaries; exercise read-only diagnostic mode.
- [x] Install backed-up launch changes, verify changes and document rollback/live checks.
- [x] Review the complete helper before reporting deployment status.

Live game audio and OSD verification remain pending; do not claim those checks passed.

Verification: policy tests, fake endpoint lifecycle tests (including failed post-write readback and manual override), 61 Chunithm levels plus smoothing interpolation, 31 SDVX levels, native instruction/table contracts and read-only real endpoint access passed. Both deployed binaries match the build. Fresh review found two lifecycle bugs; both corrected, regression-tested and re-reviewed with no remaining important findings.

SDVX additionally needs virtual headphone detection enabled: only the unbound Sound Voltex Headphone button's invert attribute changes, with an XML backup. Its PC jack cannot drive the emulated cabinet detector. No other bindings or audio mode settings change.

Concurrent-work observation: a separate task added a marked `RythmFun selective particles` block to Chunithm's launch script during final verification. Preserved it. For rollback, prefer removing only this integration's helper start line rather than restoring an old whole-script backup that predates other work.
