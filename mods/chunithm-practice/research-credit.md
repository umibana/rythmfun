# Credit-count static research (2026-11-03)

Read-only inspection of `C:/Users/Lost/Documents/Games/CHUNITHM Mate/bin/chusanApp.exe`, x86 preferred base 0x400000, SHA256 bf5f17754a191210deb52e685ee9c2246ee907010a9fec436ca4b6b76eef9800. No game file or process changes were made.

## Natural completion versus early termination

`467E63 -> BBAF10(context)` is the native overall completion predicate, **not** sufficient to identify a full song. Its branches are:

1. `406DF7 -> BB2650(context+18)`: note accounting completion.
2. Otherwise if OR(context+874, context+875, context+876)==1, `406762 -> C66500(context+770)`: active byte at +1 and remaining value at +48 zero.
3. Otherwise `451DE3 -> BB9190(context+350)`: returns byte at +2A8, i.e. context+5F8 (gauge finish).

`BB2650` requires byte [object]==1. It sums the five dwords at object+4+i*0x94 (i=0..4), calls `455475 -> BB1EA0(object)`, and returns true when the latter unsigned value is >= the total. `BB1EA0` sums the judgement bins at object+30+i*0x94+j*4 (five categories and five judgement bins, with an enum-bound getter check). This first predicate is therefore the existing native all-notes-accounted-for test. The interpretation of the bins as judgements follows the surrounding score/count routines; runtime validation of this signal against a full finish is still needed.

Recommended conservative classifier for ordinary mode: capture BB2650(context+18)==true AND context+5F9==0 at Music15 exit; count at most once for the attempt. Do not classify using `(finish_raw && !skip_raw)`: an early fail may finish without the TrackSkip bit. Do not classify using BBAF10 alone. Requiring the native note-accounting completion specifically excludes early finish paths where the remaining chart is unjudged. An extremely late skip after all notes is still excluded by the skip flag.

`BB96D0` consumes evaluator output from `40D157 -> BB51E0(context+5FC)` and stores output+8/+9 into context+5F8/+5F9. At BB974D it writes context+5F8=1 when output+8==1; BB9756 writes context+5F9=1 when output+9!=0. Thus both natural gauge death and forced skip share the finish flag. These bytes are gauge termination flags, not music-clock-complete flags.

Pointer caution: DD42D0's ESI is the PlayMusic state machine; EDI is manager-data+1830. Its test [ESI+5F8] is a separate process field from [EDI+5F8].

## Transition and credit boundary

Music15 update `DD42D0` obtains context using `46D2D2 -> B106C0`, which returns [manager+4]+1830. The ordinary completion call is DD432A -> 467E63 -> BBAF10. If true, it writes a timestamp-ish value at context+870, then queues state16 or17. Normal pipeline proceeds PlayFinish, PlayAfter, Calc, outer state12 results. Snapshot completion before that cleanup rather than relying on stale finish/skip flags during selection.

Native end-credit predicate `B17DF0(manager)`:

```
data = *(manager+4)
ended = data.rawTrack >= B113D0(data)
if data.mode == 1 and data.rawTrack >= 1:
    ended |= (BBAB00(context) == 0)
return ended
```

Data.rawTrack is +20, mode +2C. The ordinary test is unsigned >=; it is not equality.

Result transition `DF4FE0` calls at DF5025 through thunk4671CF -> B17DF0, then DF502A compares AL to1. False goes to DF5072 setting outer pending state0 (native next-selection cycle). True follows ordinary end-of-credit handling (pending13 or16 after other checks).

A narrow replacement of the five-byte relative CALL at DF5025 can implement `bool __fastcall wrapper(void* manager, void* unusedEdx)` with no stack arguments, preserve ECX semantics, and return the replacement predicate in AL. Only that callsite changes, avoiding unrelated B17DF0 callers. Validate original five bytes/call target and supported image hash before patching. Obtain native result first for passthrough outside validated ordinary mode/session. Deduplicate counting by explicit per-attempt state; this end-credit call may run multiple times and must never itself increment completed-song count.

## Native total limit

`46BE3C -> B113D0` obtains configured total and additions; special modes1 and2 return3 and4 respectively. Ordinary return is capped at **9**, not7: B114C8 mov eax,9; B114CD cmp esi,eax; B114D0 cmova esi,eax. This is a cap on the *reported allowed total*, not proof that all arrays and UI tolerate arbitrary rawTrack >9. Display advancement past the existing allocation limits requires separate index/storage analysis. Do not infer unbounded safety from the end predicate.

## Remaining validation

- Confirm the note-accounting predicate becomes true on the captured full song and remains false on early skip/fail. Existing snapshot contains only finish/skip bytes, so cannot validate this retrospectively.
- Confirm count reset at a real new-credit boundary, and preserve it across selection/result state cycles.
- Audit all raw-track indexed storage/UI accesses before allowing unbounded skip attempts. The reported native total cap is not the storage capacity.
