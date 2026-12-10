# Yuancon probes — 2026-10-23

Read-only probes: Windows PnP, USB bus-reported description, Raw Input inventory, WinMM joystick capabilities and HID preparsed data.

- Confirmed USB bus description: Yuancon.
- VID/PID: 1CCF:101C.
- MI_03 Col01: HID joystick, input report 16 bytes; WinMM joystick 2, 32 buttons, 6 axes; Raw Input reports 1 button capability and 8 value capabilities.
- MI_03 Col02: mouse interface present. Preparsed HID capabilities not available through Raw Input query.
- MI_03 Col03: keyboard interface present. Preparsed HID capabilities not available through Raw Input query.
- MI_02: HID gamepad collection, input report 9 bytes, no button capabilities and 1 value capability; WinMM joystick 1 advertises 0 buttons/axes. Do not use this empty collection for binding.
- Separate Xbox-compatible controller: 045E:028E, WinMM joystick 0.
- Earlier Start capture: joystick 2, mask 256 (button 9), now confirmed to be the Yuancon.

The controller exposes multiple interfaces concurrently. Enumeration does not establish which interfaces emit events in its current firmware mode.
No physical button input was requested during these probes. A/Z on extra buttons remains user-observed, not measured. No speculative binding was saved. No output reports, firmware updates or mode-change commands were sent.

Next binding session: use Yuancon MI_03 Col01 for joystick buttons, or Raw Input keyboard events scoped to MI_03 Col03 for keyboard mode. Capture the extra buttons to determine their actual events. Preserve existing Page Up subscreen toggle until confirmed.
