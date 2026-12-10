# Yuancon SDVX Lite 3 lights — 2026-10-23

Device: 1CCF:101C. No firmware changes or serial commands sent.

- MI_03 Col01 joystick: no HID output reports.
- MI_02: declares a 9-byte output report, ID 0, ordinal usages 1..8 (8-bit values).
- Current Spice light bindings target MI_02, but only four gameplay lamps were assigned.
- With spice64/spicecfg closed, three all-on/all-off pulses using WriteFile (same final HID write path as Spice2x) all failed with Windows error 31, zero bytes written.
- User confirmed no physical light change.
- Three additional pulses using HidD_SetOutputReport also all failed with Windows error 31.

Conclusion: current device mode/firmware rejects both standard HID output transports. This does not prove that every Yuancon revision or mode is incapable of lighting output. Completing the Spice bindings alone will not resolve the observed transport failure. No light bindings were changed.

Manufacturer product/manual entry: https://yuancon.store/controller/sdvxlite
Manufacturer RGB feature description: https://yuancon.io/products/sdvx-lite
Spice output implementation inspected: sdvx-setup-stage/spice2x/rawinput/rawinput.cpp
