#include "practice_policy.h"
#undef NDEBUG
#include <cassert>
#include <cstdio>
using practice::Credit;
static void start(Credit& c,unsigned raw,uintptr_t song) {
    c.observe(10,20,raw,true); c.arm(song,raw);
}
int main() {
    Credit c;
    // The user's sequence: skip, full, skip, full, full, full => six attempts.
    const bool full[]={false,true,false,true,true,true};
    for(unsigned i=0;i<6;++i) {
        start(c,i,100+i);c.finish(full[i],!full[i]);
        c.finish(true,false); // repeated native finish getter must not count twice
        assert(c.completed==(i==0?0:i==1?1:i==2?1:i==3?2:i==4?3:4));
        assert(c.end(true)==(i==5));
        assert(c.end(false)==(i==5));
    }
    // Many skips must not spend the four-song allowance or wrap the count.
    Credit many;
    for(unsigned i=0;i<30;++i){start(many,i,1000+i);many.finish(false,true);assert(!many.end(true));}
    for(unsigned i=30;i<34;++i){start(many,i,1000+i);many.finish(true,false);assert(many.end(false)==(i==33));}
    // A failure before the last note does not count, even without TrackSkip.
    Credit early;start(early,0,200);early.finish(false,false);assert(early.completed==0&&!early.end(true));
    start(early,1,201);early.finish(true,true);assert(early.completed==0); // skip at final-note boundary
    // No observations / mid-credit attachment / wrong mode => native behavior.
    Credit unknown;assert(unknown.end(true));assert(!unknown.end(false));
    unknown.observe(10,20,2,true);unknown.arm(200,2);unknown.finish(true,false);assert(unknown.end(true));assert(unknown.completed==0);
    Credit modes;start(modes,0,300);modes.finish(true,false);
    modes.observe(10,20,1,false);assert(modes.end(true));assert(!modes.end(false));
    // Reset on raw index regression or new owner. Do not inherit stale skip flags.
    c.observe(10,20,0,true);assert(c.completed==0);c.arm(400,0);assert(c.end(true));
    c.finish(true,false);assert(c.completed==1&&!c.end(true));
    c.observe(11,21,0,true);assert(c.completed==0);c.arm(401,0);c.finish(true,false);assert(c.completed==1);
    c.arm(401,0);c.finish(true,false);assert(c.completed==1); // same music allocation and raw index
    // Unexpected owner/attempt mismatch cannot credit a stale completion.
    c.arm(402,5);c.finish(true,false);assert(c.completed==1);
    puts("PASS credit scenarios: skips, early failures, four natural completions, 34 attempts, resets and duplicate callbacks");
}
