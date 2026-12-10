# Buriki no Dance: particle reduction investigation

Reference: user reports third song Buriki no Dance dropping to approximately 96 FPS with dense slides and air movements. Exact event timestamp is unknown. Do not treat an automatically selected time range as a confirmed song boundary.

## Capture evidence

PresentMon 2.6.0, signed by Intel, completed a 15-minute capture of chusanApp.exe PID 24296 starting at approximately 23:04:20 local time on October 28. CSV contains 105,984 frames. Files are in `C:/Users/Lost/Downloads/Tasoller-Supernova/fps-analysis/`.

The export's date-time values differ from the observed Windows clock by approximately three hours; relative offsets were used for candidate selection. A 588–598 second candidate interval contains 1,151 frames. It is close to the report but is not an exact annotated song interval.

Candidate interval metrics (milliseconds):

| Metric | Mean | p95 | Maximum |
| --- | ---: | ---: | ---: |
| Between presents | 8.69 | 11.04 | 20.61 |
| GPU busy | 3.49 | 6.17 | 10.07 |
| CPU busy | 1.05 | 1.66 | 3.50 |
| In Present API | 7.64 | 9.91 | 18.01 |

Only five GPU-busy samples exceed the 8.333 ms frame budget in this interval. GPU load can exceed budget briefly, but these data do not establish sustained GPU saturation or prove particles cause the reported 96 FPS. Present API waiting is significant; it can include presentation synchronization and queue backpressure and does not by itself identify their cause.

All candidate frames use D3D9 `Composed: Copy with GPU GDI`. The game currently runs windowed. This presentation path is a separate candidate for controlled testing after the particle hypothesis; do not change both at once.

## Existing effect mod

The original local source package `chuni-performance-2026-10-06.zip` explicitly documents that particle suppression was not implemented. Existing controls disable bloom/bloom2 and blur, with separate radial blur, DOF, and FXAA flags. Recent logs confirm active bloom suppression. Therefore the existing INI cannot remove note particles merely by enabling its remaining switches.

Read-only executable inspection finds engine particle classes, `MaxParticleNum`, and `NotesEffectTableRecord` / `NotesCharaEffectTableRecord`. These are investigation leads, not verified configuration controls or safe patch addresses. There is no verified selective particle hook yet.

## Proposed direction

Investigate a configurable reduction of decorative note sparks and trails, preserving actual note geometry, slide paths, air indicators, judgement text, sound, timing and input. Prefer an existing native setting if verified. Otherwise a new mod needs verified effect classification and executable compatibility checks; never apply a generic particle-class early return or delete effect assets based only on string names.

Disabling all particle systems could remove essential gameplay cues or unrelated UI effects. A transparent texture would not necessarily remove draw calls or simulation cost. Neither is currently a justified shortcut.

Acceptance requires replaying the same chart/difficulty after a reversible, isolated change and comparing the relevant section, including visual readability and frame-time distribution. No game files, effect settings, presentation settings or active process memory were modified during this investigation.
