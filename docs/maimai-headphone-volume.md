# Maimai headphone volume — 2026-10-29

Target: `C:\Users\Lost\Documents\Games\MAIMAI CIRCLE+\Package`, headphones connected directly to the PC.

## Finding and applied change

Installed AquaMai version: `1.8.15-g35b63df`. Its existing `GameSystem.VolumeSync` feature was disabled in `AquaMai.toml`. Enabled that section by changing only `#[GameSystem.VolumeSync]` to `[GameSystem.VolumeSync]`.

Backup: `AquaMai.toml.before-volume-sync-20261029-140937` in the same package directory. Restore it with the game closed to undo the change.

VolumeSync maps player 1's headphone adjustment to the game's internal master volume and updates active sound players. It does not set Windows device volume or simulate multimedia keys, so its implementation does not invoke the Windows volume overlay. On this PC stereo output is configured; eight-channel output defaults to false in the installed AquaMai assembly. Exclusive audio remains enabled. This feature affects all of the game's stereo output, including PC headphones, rather than independently controlling headphones and speakers.

Reference: [VolumeSync at the installed AquaMai revision](https://github.com/MuNET-OSS/AquaMai/blob/35b63df/AquaMai.Mods/GameSystem/VolumeSync.cs).

## Verification

- Read the installed embedded AquaMai.Mods assembly with Mono.Cecil and confirmed VolumeSync's methods and internal audio adjustment.
- Checked the installed game assembly for the SoundCtrl methods and PlayerObj members used by VolumeSync.
- Read back the saved configuration and compared against the backup: only the intended section activation changed.
- Maimai was already running when the configuration changed. It was left running. The existing process has not loaded the change.

## Pending live check

Restart maimai normally, then confirm `AquaMai.Mods.GameSystem.VolumeSync` and `VolumeSync - Initializing` in `MelonLoader/Latest.log`, without patch errors. Start at a low headphone setting and compare two levels during music playback. Confirm audible change and no Windows volume overlay. Check that changing songs retains the selected level. Do not mark the live integration verified until this check succeeds.

Chunithm and SOUND VOLTEX are subsequent integrations; no changes were made to them.

## Magical installation correction — 2026-10-29

During the user's volume test, Win32_Process identified the running game as `MAIMAI MAGICAL + OMNIMIX/Package/Sinmai.exe`, not Circle Plus. Its AquaMai `1.9.11-g4732cda` still had VolumeSync disabled. Thus the user-reported small volume changes and low maximum were not a live test of the enabled Circle Plus integration.

Inspected Magical's installed embedded VolumeSync assembly and confirmed it sets the internal master volume from player 1's headphone control. Enabled only `[GameSystem.VolumeSync]` in Magical's `AquaMai.toml`, preserving stereo and the existing audio mode. Backup: `AquaMai.toml.before-volume-sync-20261029-144049` in Magical's Package directory. Readback matches the expected one-section change. Game remained running; restart needed.

No amplification or step multiplier was added. The existing HeadphoneVolumeMultiply option modifies headphone AISAC controls 2/3, whereas VolumeSync adjusts master controls 4/5, so enabling that multiplier alone is not a verified solution for this stereo path. First verify the newly enabled integration in the actual tested installation, then assess the remaining maximum-volume requirement.
