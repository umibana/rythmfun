# Skip-scoped timer research — SDHD 2.50

Static read-only analysis, 2026-11-03. EXE SHA256 bf5f17754a191210deb52e685ee9c2246ee907010a9fec436ca4b6b76eef9800; preferred base 0x400000. No game memory/process/UI changes performed.

## PlayFinish 3000 ms visual hold

- PlayFinish initializer DD29D0 invokes 40A579 -> D04B60 with argument4 on owned wrapper `[music+6C]`. This queues wrapper Impl pending state4. Impl is `[wrapper+8]`, vtable191C33C (constructor D03C90).
- Handler registration D02740 assigns state4 init4460BF->D024B0, update402C02->D03080. Callback triplets start handler+4, stride12; state4 initializer schedules nested timer/state object `Impl+1F0` state13 (unless already finished).
- Native sequence13 -> optional14 ->15. State15 starts animation at D033DB, executes4624A9 atD033E2, schedules nested16 atD033EB, then initializes its timer.
- Normal timer call D03428: `ecx=Impl+1F0`, argument3000 (possibly4000 for another manager predicate), call4240A5->1022FC0, return addressD0342D.
- State16 dispatches only D036C6: timer remaining44BC40->1022E20; when zero it schedules25 atD036D1. State25 is the readiness condition D04E50 checks, used by native PlayFinish updateDD3E10. DD3E75 and later PlayAfter callbacks remain intact.
- Thus changing only the duration argument3000 to0 for exact callerD0342D and exact owned timer identity shortens the fixed visual hold without forcing current/pending state or bypassing callbacks. Runtime observation is still needed to validate visual behavior.
- Suggested guards: active consumed skip session, outerPlay11, exact child music pointer/vtable1924BF8 and state18, normal mode0, owned wrapper pointer and Impl vtable191C33C, self equals Impl+1F0, callerD0342D, argument3000.
- Timer initializer1022FC0 signature `void __thiscall(void*, uint32_t milliseconds)`, ret4. It resets stopwatch at self+4 with449FA3 and stores duration self+2C. First11 bytes: `56 8B F1 8D 4E 04 E8 D8 6F 42 FF`. Remaining getter1022E20 simply returns max(duration-elapsed,0).
- Other holds exist: callerD03409=4000 andD0335E=4000 for alternate manager paths; callerD03447=2000 for nested17. These were not selected for initial normal skip scope.

## Score acceptance delay1000 ms

- Score Impl vtable191BCD8 (constructorCEDC5F). Result owner chain described in existing results.md: outer child musicResult+68 wrapper ->+8 ResultAll Impl ->+7C score wrapper ->+8 score Impl.
- CED5C0 native score animation state machine waits through nested1..5. After state5 timer expires, CED6B1 pushes1000; CED6B6 loads scoreImpl+BFC; CED6BC calls4295E1->1205CB0, returnCED6C1. It then initializes separate tab control delay+C24 to1000 and schedules nested6.
- Exact score+BFC timer only gates acceptance65 viaCEEF04 andCF59D2. Reducing its duration to0 keeps animation states1..5, native event enabled checks, state6 acceptance, later result callbacks and persistence intact. Leave+C24 alone.
- Initializer1205CB0 signature `void __thiscall(void*,uint32_t milliseconds)`, ret4. Duration self+4; expired byte self+8; stopwatch self+C. First14 bytes: `56 57 8B F9 8D 4F 0C C7 47 04 00 00 00 00`. It stops/resets stopwatch and stores supplied duration.
- Remaining getter422E71->1205BB0 returns max(duration-elapsed,0), latching expired flag on exhaustion.
- Suggested guards: consumed skip session, outer12, normal0, owner chain/vtables validated, self==scoreImpl+BFC, callerCED6C1, argument1000.

No generic timer remaining getter should be overridden. Change only initialization arguments for exact owned objects and exact callers, and invoke original timer initializer normally.

## Implementation verification details

Requested conservative replacement durations: PlayFinish3000 ->150 ms; score1000 ->100 ms.

- Raw prologue8 at1022FC0: `56 8B F1 8D 4E 04 E8 D8`.
- Raw prologue8 at1205CB0: `56 57 8B F9 8D 4F 0C C7`.
- Call5 atD03428: `E8 78 0C 72 FF`, target4240A5 thunk->1022FC0; returnD0342D.
- Call5 atCED6BC: `E8 20 BF 73 FF`, target4295E1 thunk->1205CB0; returnCED6C1.

Score ownership graph verified independently: E11A82 gives result child vtable192B28C; E11AC0 stores its resultAll wrapper at child+68. ResultAll completion getterD00460 explicitly dereferences wrapper+8 before reading Impl+10. CFE905 stores score wrapper at ResultAllImpl+7C. CFD973 passes that wrapper to418921->CEF690, which explicitly loads `[ecx+8]` atCEF692, then queries nested state at scoreImpl+1E8. Therefore the complete timer identity is `get(get(get(get(resultChild+68)+8)+7C)+8)+BFC`, with checks at each step (ResultAllImpl vtable191C1E8, scoreImpl vtable191BCD8).
