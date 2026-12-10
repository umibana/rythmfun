// Native adapter tests run only in this local x86 fixture, never in the game.
#include "practice.cpp"
#undef NDEBUG
#include <cassert>
static void put(uintptr_t p,uint32_t v){memcpy((void*)p,&v,4);}
static bool __attribute__((thiscall)) complete(void*){SetLastError(1234);return true;}
static uint64_t __attribute__((thiscall)) timer_return(void*,unsigned duration){SetLastError(4321);return 0xfedcba9800000000ULL|duration;}
int main(){
 base=(uintptr_t)VirtualAlloc(nullptr,0x2000000,MEM_COMMIT|MEM_RESERVE,PAGE_EXECUTE_READWRITE);
 assert(base);
 auto fixture=(uintptr_t)VirtualAlloc(nullptr,0x10000,MEM_COMMIT|MEM_RESERVE,PAGE_READWRITE);assert(fixture);
 const uintptr_t mgr=fixture,data=fixture+0x100,finish_wrapper=fixture+0x5000,finish_impl=fixture+0x5100;
 outer=fixture+0x4000;music=fixture+0x4200;context=data+0x1830;
 put(at(0x1cb969c),mgr);put(mgr+4,data);put(data+0x2c,0);put(data+0x20,0);
 put(outer,at(0x1929e48));put(outer+0x10,11);put(outer+0x40,music);
 put(music,at(0x1924bf8));put(music+0x10,18);put(music+0x6c,finish_wrapper);
 put(finish_wrapper+8,finish_impl);put(finish_impl,at(0x191c33c));
 active=1;policy.pending=policy.consumed=true;policy.started=GetTickCount64();
 const auto visual=(void*)(finish_impl+0x1f0);
 assert(visual_duration(visual,at(0xd0342d),3000)==150);
 assert(visual_duration(visual,at(0xd0342d)+1,3000)==3000);
 assert(visual_duration((void*)(finish_impl+0x1f4),at(0xd0342d),3000)==3000);
 assert(visual_duration(visual,at(0xd0342d),4000)==4000);
 policy.consumed=false;assert(visual_duration(visual,at(0xd0342d),3000)==3000);policy.consumed=true;
 const auto start=policy.started;policy.started=GetTickCount64()-120001;
 assert(visual_duration(visual,at(0xd0342d),3000)==3000);policy.started=start;
 put(finish_impl,0);assert(visual_duration(visual,at(0xd0342d),3000)==3000);put(finish_impl,at(0x191c33c));
 put(data+0x2c,1);assert(visual_duration(visual,at(0xd0342d),3000)==3000);put(data+0x2c,0);
 put(music+0x10,15);assert(visual_duration(visual,at(0xd0342d),3000)==3000);
 const uintptr_t child=fixture+0x6000,aw=fixture+0x6100,all=fixture+0x6200,sw=fixture+0x6500,score=fixture+0x6600;
 put(outer+0x10,12);put(outer+0x40,child);put(child,at(0x192b28c));put(child+0x68,aw);
 put(aw+8,all);put(all,at(0x191c1e8));put(all+0x7c,sw);put(sw+8,score);put(score,at(0x191bcd8));
 const auto timer=(void*)(score+0xbfc);
 assert(score_duration(timer,at(0xced6c1),1000)==100);
 assert(score_duration(timer,at(0xced6c1)+1,1000)==1000);
 assert(score_duration((void*)(score+0xc24),at(0xced6c1),1000)==1000);
 put(all,0);assert(score_duration(timer,at(0xced6c1),1000)==1000);put(all,at(0x191c1e8));
 policy.pending=false;assert(score_duration(timer,at(0xced6c1),1000)==1000);policy.pending=true;
 fast_skip=false;assert(score_duration(timer,at(0xced6c1),1000)==1000);fast_skip=true;
 // Outside the two selected callsites, preserve the original EDX:EAX result.
 visual_timer_original=score_timer_original=timer_return;
 assert(visual_timer_hook(visual,nullptr,3000)==(0xfedcba9800000000ULL|3000));assert(GetLastError()==4321);
 assert(score_timer_hook(timer,nullptr,1000)==(0xfedcba9800000000ULL|1000));assert(GetLastError()==4321);
 // Exercise the real completion adapter with a pure all-notes getter stub.
 auto notes=(uint8_t*)at(0xbb2650);notes[0]=0xb0;notes[1]=1;notes[2]=0xc3;
 FlushInstructionCache(GetCurrentProcess(),notes,3);
 put(outer+0x10,11);put(outer+0x40,music);put(music+0x10,15);
 finish_original=complete;credit.observe(outer,data,0,true);
 assert(finish_hook((void*)context,nullptr));assert(GetLastError()==1234);assert(credit.completed==1);
 finish_hook((void*)context,nullptr);assert(credit.completed==1);
 // Next attempt skips after the all-notes boundary: skip still excluded.
 put(data+0x20,1);((uint8_t*)context)[0x5f9]=1;finish_hook((void*)context,nullptr);assert(credit.completed==1);
 // Early failure without TrackSkip must also be excluded.
 put(data+0x20,2);((uint8_t*)context)[0x5f9]=0;notes[1]=0;FlushInstructionCache(GetCurrentProcess(),notes,3);
 finish_hook((void*)context,nullptr);assert(credit.completed==1);
 put(outer+0x10,12);assert(!end_result((void*)mgr,at(0xdf502a),true));
 assert(end_result((void*)mgr,at(0xdf502a)+1,true));
 assert(end_result((void*)(mgr+4),at(0xdf502a),true));
 put(data+0x2c,1);assert(end_result((void*)mgr,at(0xdf502a),true));put(data+0x2c,0);
 practice_enabled=false;assert(end_result((void*)mgr,at(0xdf502a),true));practice_enabled=true;
 puts("PASS x86 native adapters: owned timer chains, exact callers/modes, native finish/skip classification, LastError and scoped credit override");
 VirtualFree((void*)base,0,MEM_RELEASE);VirtualFree((void*)fixture,0,MEM_RELEASE);
}
