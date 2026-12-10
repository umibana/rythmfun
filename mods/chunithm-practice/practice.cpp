#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <bcrypt.h>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <cwchar>
#include "MinHook.h"
#include "policy.h"
#include "local_profile.h"
#include "practice_policy.h"
namespace {
using Frame=void(__thiscall*)(void*);
using Calculate=void(__thiscall*)(void*,void*,void*);
using Finished=bool(__thiscall*)(void*);
// These integer-only initializers leave the duration in EAX. Preserve both
// integer return registers so unrelated callers retain the native return.
using Timer=uint64_t(__thiscall*)(void*,unsigned);
Finished finish_original=nullptr,end_original=nullptr;
Timer visual_timer_original=nullptr,score_timer_original=nullptr;
bool practice_enabled=true,fast_skip=true;
practice::Credit credit;
volatile LONG practice_status=0;
Frame frame_original;Calculate calculate_original;
uintptr_t base=0,outer=0,music=0,context=0;
volatile LONG active=0;
SRWLOCK lock=SRWLOCK_INIT;
escape::Policy policy;
HANDLE skip_event=nullptr;
volatile LONG skip_requested=0;
bool tasoller_enabled=true;
unsigned logged_outer=~0u,logged_music=~0u,pulse_mask=0;
wchar_t config[MAX_PATH],logpath[MAX_PATH];
struct Guard { Guard(){AcquireSRWLockExclusive(&lock);} ~Guard(){ReleaseSRWLockExclusive(&lock);} };
uintptr_t at(uintptr_t va){return base+va-0x400000;}
bool read(uintptr_t p,void* out,size_t n){SIZE_T got=0;return p&&ReadProcessMemory(GetCurrentProcess(),(void*)p,out,n,&got)&&got==n;}
uint32_t get(uintptr_t p){uint32_t v=0;read(p,&v,4);return v;}
uint8_t byte(uintptr_t p){uint8_t v=0xff;read(p,&v,1);return v;}
void log(const char* s){FILE* f=_wfopen(logpath,L"a");if(f){fprintf(f,"%llu %s\n",GetTickCount64(),s);fclose(f);}}
uintptr_t manager(){return get(at(0x1cb969c));}
bool normal(){auto m=manager();auto t=get(m+4);uint32_t mode=~0u;return m&&t&&read(t+0x2c,&mode,4)&&mode==0;}
uintptr_t current_context(){auto m=manager();auto t=get(m+4);return m&&t?t+0x1830:0;}
bool outer_valid(unsigned state){return outer&&get(outer)==at(0x1929e48)&&get(outer+0x10)==state;}
bool safe_play(){
 return normal()&&outer_valid(11)&&get(outer+0x14)==0xffffffff&&
  music&&get(outer+0x40)==music&&get(music)==at(0x1924bf8)&&
  get(music+0x10)==15&&get(music+0x14)==0xffffffff&&byte(music+0x65)==0&&
  byte(music+0x5f8)==0&&context&&context==current_context()&&
  byte(context+0x874)==0&&byte(context+0x875)==0&&byte(context+0x876)==0;
}
bool foreground(){DWORD pid=0;GetWindowThreadProcessId(GetForegroundWindow(),&pid);return pid==GetCurrentProcessId();}
bool fn1_tap(bool safe){
 const DWORD requested=(DWORD)InterlockedExchange(&skip_requested,0);
 if(!requested)return false;
 const bool fresh=DWORD(GetTickCount()-requested)<250;
 char message[160];
 snprintf(message,sizeof(message),"INPUT launcher FN1 safe=%u focused=%u fresh=%u outer=%u music=%u",safe,foreground(),fresh,get(outer+0x10),get(music+0x10));
 log(message);
 return safe&&fresh;
}
void __fastcall frame_hook(void* self,void*){
 if(InterlockedCompareExchange(&active,0,0)){
  Guard guard;
  auto p=(uintptr_t)self;
  if(get(p)==at(0x1929e48)){
   if(outer!=p){policy.stop();outer=p;}
   const bool was=policy.pending;
   const unsigned outer_state=get(p+0x10);
   auto data=get(manager()+4);
   if(practice_enabled)credit.observe(p,data,get(data+0x20),normal());
   policy.observe(get(p+0x10),GetTickCount64());
   if(was&&!policy.pending)log("RESET menu, state change or deadline");
   if(!policy.pending){music=get(p+0x40);context=current_context();}
   const bool focused=foreground();
   const bool safe=safe_play();
   if(practice_enabled&&normal()&&outer_state==11&&music&&get(music+0x10)==15)
    credit.arm(music,get(data+0x20));
   const bool tap=fn1_tap(focused&&safe);
   const bool down=(GetAsyncKeyState(VK_ESCAPE)&0x8000)!=0||tap;
   if(down&&!policy.held&&focused){
    char message[320];auto m=manager();auto t=get(m+4);
    snprintf(message,sizeof(message),"KEY %s safe=%u outer=%08lx state=%u music=%08lx state=%u mode=%u context=%08lx modes=%u/%u/%u party=%u pending=%u",
     tap?"TASOLLER FN1":"ESC",safe,(unsigned long)outer,outer_state,(unsigned long)music,get(music+0x10),get(t+0x2c),
     (unsigned long)context,byte(context+0x874),byte(context+0x875),byte(context+0x876),byte(music+0x5f8),policy.pending);
    log(message);
   }
   if(policy.poll(down,focused,safe,GetTickCount64())){
    pulse_mask=0;logged_outer=logged_music=~0u;log(tap?"ARM TASOLLER FN1 native track skip":"ARM ESC native track skip");
   }
   if(policy.pending){
    auto child=get(p+0x40);unsigned child_state=get(child+0x10);
    if(outer_state!=logged_outer||child_state!=logged_music){
     char message[160];snprintf(message,sizeof(message),"STATE outer=%u child=%u childptr=%08lx consumed=%u",outer_state,child_state,(unsigned long)child,policy.consumed);
     log(message);logged_outer=outer_state;logged_music=child_state;
    }
   }
  }
 }
 frame_original(self);
}
void __fastcall calculate_hook(void* self,void*,void* input,void* output){
 calculate_original(self,input,output);
 if(!InterlockedCompareExchange(&active,0,0)||!output)return;
 Guard guard;
 if((uintptr_t)self!=context+0x5fc||!safe_play()||!policy.consume(GetTickCount64()))return;
 // Exact native TrackSkip result from BB571D..BB5752. The original caller
 // consumes this result, updates gameplay flags and follows normal cleanup.
 auto out=(uint8_t*)output;double zero=0;memcpy(out,&zero,8);out[8]=out[9]=1;
 auto state=(uint8_t*)self;state[0x11e]=state[0x11f]=1;
 log("TRIGGER native TrackSkip result; normal finish pipeline retained");
}
bool ordinary_context(void* self){
 return normal()&&outer_valid(11)&&music&&get(outer+0x40)==music&&
  get(music)==at(0x1924bf8)&&get(music+0x10)==15&&
  (uintptr_t)self==current_context()&&context==(uintptr_t)self&&
  byte(context+0x874)==0&&byte(context+0x875)==0&&byte(context+0x876)==0;
}
bool __fastcall finish_hook(void* self,void*){
 const bool returned=finish_original(self);const DWORD saved=GetLastError();
 if(returned&&practice_enabled&&InterlockedCompareExchange(&active,0,0)){
  Guard guard;
  if(ordinary_context(self)){
   auto data=get(manager()+4);
   credit.observe(outer,data,get(data+0x20),true);credit.arm(music,get(data+0x20));
   if(credit.valid&&credit.armed&&!credit.finished){
    using AllNotes=bool(__thiscall*)(void*);
    const bool all=((AllNotes)at(0xbb2650))((void*)(context+0x18));
    const bool skipped=byte(context+0x5f9)!=0;
    credit.finish(all,skipped);
    char message[180];snprintf(message,sizeof(message),"PRACTICE finish raw=%u all_notes=%u skip=%u completed=%u/4",get(data+0x20),all,skipped,credit.completed);log(message);
   }
  }
 }
 SetLastError(saved);return returned;
}
bool end_result(void* self,uintptr_t caller,bool returned){
 bool result=returned;
 if(practice_enabled&&InterlockedCompareExchange(&active,0,0)&&caller==at(0xdf502a)){
  Guard guard;auto data=get(manager()+4);
  if(normal()&&outer_valid(12)&&(uintptr_t)self==manager()&&credit.owner==outer&&credit.data==data){
   result=credit.end(returned);
   char message[180];snprintf(message,sizeof(message),"PRACTICE credit raw=%u completed=%u/4 observed=%u native_end=%u end=%u",get(data+0x20),credit.completed,credit.finished,returned,result);log(message);
  }
 }
 return result;
}
bool __fastcall end_hook(void* self,void*){
 const auto caller=(uintptr_t)__builtin_return_address(0);
 const bool returned=end_original(self);const DWORD saved=GetLastError();
 const bool result=end_result(self,caller,returned);SetLastError(saved);return result;
}
// Diagnostic timer trace: every call to the two native timer initializers,
// with its caller, so fixed waits can be attributed to exact call sites.
// The hooks only append to a ring; a separate thread writes the file.
struct TraceRow{uint64_t tick;uint32_t caller,self,duration,applied,thread;uint8_t kind;};
constexpr uint32_t trace_size=65536;
TraceRow trace_ring[trace_size];
uint32_t trace_head=0,trace_tail=0,trace_lost=0;
SRWLOCK trace_lock=SRWLOCK_INIT;
volatile LONG trace_on=0;
wchar_t tracepath[MAX_PATH];
void trace_push(uint8_t kind,uintptr_t caller,void* self,unsigned duration,unsigned applied){
 if(!InterlockedCompareExchange(&trace_on,0,0))return;
 AcquireSRWLockExclusive(&trace_lock);
 if(trace_head-trace_tail<trace_size){
  auto& row=trace_ring[trace_head++&(trace_size-1)];
  row.tick=GetTickCount64();row.caller=(uint32_t)(caller-base+0x400000);row.self=(uint32_t)(uintptr_t)self;
  row.duration=duration;row.applied=applied;row.thread=GetCurrentThreadId();row.kind=kind;
 }else ++trace_lost;
 ReleaseSRWLockExclusive(&trace_lock);
}
DWORD WINAPI trace_writer(void*){
 FILE* file=_wfopen(tracepath,L"w");
 if(!file){log("TRACE cannot create timer trace file");InterlockedExchange(&trace_on,0);return 0;}
 fputs("# chuni-practice timer trace v1: kind A=0x1022FC0 B=0x1205CB0; caller is the return address at preferred base 0x400000\n"
       "tick_ms\tkind\tcaller\tself\tduration_ms\tapplied_ms\tthread\n",file);
 fflush(file);
 static TraceRow batch[4096];
 unsigned long long bytes=0;
 for(;;){
  Sleep(250);
  for(;;){
   uint32_t count=0;
   AcquireSRWLockExclusive(&trace_lock);
   while(trace_tail!=trace_head&&count<4096)batch[count++]=trace_ring[trace_tail++&(trace_size-1)];
   ReleaseSRWLockExclusive(&trace_lock);
   if(!count)break;
   for(uint32_t i=0;i<count;++i){
    const auto& r=batch[i];
    const int written=fprintf(file,"%llu\t%c\t%08lx\t%08lx\t%lu\t%lu\t%lu\n",r.tick,r.kind?'B':'A',(unsigned long)r.caller,
     (unsigned long)r.self,(unsigned long)r.duration,(unsigned long)r.applied,(unsigned long)r.thread);
    if(written>0)bytes+=(unsigned)written;
   }
   fflush(file);
  }
  if(bytes>96ull*1024*1024){
   InterlockedExchange(&trace_on,0);fputs("# size cap reached; trace stopped\n",file);fclose(file);
   log("TRACE timer trace reached 96 MB and stopped");return 0;
  }
 }
}
bool skip_session(){
 return fast_skip&&policy.pending&&policy.consumed&&normal()&&
  context==current_context()&&GetTickCount64()-policy.started<=120000;
}
unsigned visual_duration(void* self,uintptr_t caller,unsigned duration){
 {Guard guard;
  if(duration==3000&&caller==at(0xd0342d)&&skip_session()&&outer_valid(11)&&
     music&&get(outer+0x40)==music&&get(music)==at(0x1924bf8)&&get(music+0x10)==18){
   auto wrapper=get(music+0x6c);auto impl=get(wrapper+8);
   if(impl&&get(impl)==at(0x191c33c)&&(uintptr_t)self==impl+0x1f0){duration=150;log("PRACTICE fast PlayFinish hold 3000 -> 150 ms");}
  }
 }
 return duration;
}
uint64_t __fastcall visual_timer_hook(void* self,void*,unsigned duration){
 const auto caller=(uintptr_t)__builtin_return_address(0);const DWORD saved=GetLastError();
 const unsigned requested=duration;duration=visual_duration(self,caller,duration);trace_push(0,caller,self,requested,duration);
 SetLastError(saved);return visual_timer_original(self,duration);
}
unsigned score_duration(void* self,uintptr_t caller,unsigned duration){
 {Guard guard;
  if(duration==1000&&caller==at(0xced6c1)&&skip_session()&&outer_valid(12)){
   auto child=get(outer+0x40);auto all_wrapper=get(child+0x68);auto all=get(all_wrapper+8);
   auto score_wrapper=get(all+0x7c);auto score=get(score_wrapper+8);
   if(get(child)==at(0x192b28c)&&get(all)==at(0x191c1e8)&&get(score)==at(0x191bcd8)&&
      (uintptr_t)self==score+0xbfc){duration=100;log("PRACTICE fast score input hold 1000 -> 100 ms");}
  }
 }
 return duration;
}
uint64_t __fastcall score_timer_hook(void* self,void*,unsigned duration){
 const auto caller=(uintptr_t)__builtin_return_address(0);const DWORD saved=GetLastError();
 const unsigned requested=duration;duration=score_duration(self,caller,duration);trace_push(1,caller,self,requested,duration);
 SetLastError(saved);return score_timer_original(self,duration);
}
bool supported();
DWORD WINAPI worker(void* module){
 struct FailedStatus{~FailedStatus(){InterlockedCompareExchange(&practice_status,-1,0);}} failed_status;
 auto n=GetModuleFileNameW((HMODULE)module,config,MAX_PATH);if(!n||n>=MAX_PATH)return 0;
 auto slash=wcsrchr(config,L'\\');if(!slash)return 0;slash[1]=0;
 if(wcslen(config)+20>=MAX_PATH)return 0;
 wcscpy(logpath,config);wcscat(logpath,L"chuni-escape.log");wcscat(config,L"chuni-escape.ini");
 if(!GetPrivateProfileIntW(L"escape",L"enabled",0,config)){log("DISABLED");return 0;}
 tasoller_enabled=GetPrivateProfileIntW(L"escape",L"tasoller_fn1",1,config)!=0;
 if(!supported()){log("REFUSED EXE hash");InterlockedExchange(&practice_status,-1);return 0;}base=(uintptr_t)GetModuleHandleW(nullptr);
 wchar_t practice_config[MAX_PATH];wcscpy(practice_config,config);auto end=wcsrchr(practice_config,L'\\');if(!end)return 0;end[1]=0;wcscat(practice_config,L"chuni-practice.ini");
 practice_enabled=GetPrivateProfileIntW(L"practice",L"enabled",1,practice_config)!=0;
 fast_skip=GetPrivateProfileIntW(L"practice",L"fast_skip",1,practice_config)!=0;
 // The existing tracks module validates the unhooked end predicate during startup.
 // Wait for its published result before installing our MinHook detour there.
 const auto deadline=GetTickCount64()+15000;
 for(;;){
  auto module=GetModuleHandleW(L"chuni-tracks.dll");
  using Status=LONG(__cdecl*)();auto status=module?(Status)GetProcAddress(module,"ChuniTracksStatus"):nullptr;
  if(status&&status()==1)break;
  if((status&&status()<0)||GetTickCount64()>=deadline){log("REFUSED practice: tracks initialization unavailable; no hooks installed");InterlockedExchange(&practice_status,-1);return 0;}
  Sleep(25);
 }
 struct Hook{uintptr_t va;BYTE bytes[8];void* detour;void** original;};
 Hook hooks[]={
  {0xdf50f0,{0x56,0x8b,0xf1,0x80,0x7e,0x65,0x00,0x75},(void*)frame_hook,(void**)&frame_original},
  {0xbb51e0,{0x55,0x8b,0xec,0x83,0xe4,0xf8,0x83,0xec},(void*)calculate_hook,(void**)&calculate_original},
  {0xbbaf10,{0x53,0x56,0x8b,0xf1,0x32,0xdb,0x8d,0x4e},(void*)finish_hook,(void**)&finish_original},
  {0xb17df0,{0x53,0x56,0x8b,0x71,0x04,0x32,0xdb,0x57},(void*)end_hook,(void**)&end_original},
  {0x1022fc0,{0x56,0x8b,0xf1,0x8d,0x4e,0x04,0xe8,0xd8},(void*)visual_timer_hook,(void**)&visual_timer_original},
  {0x1205cb0,{0x56,0x57,0x8b,0xf9,0x8d,0x4f,0x0c,0xc7},(void*)score_timer_hook,(void**)&score_timer_original}};
 for(auto& h:hooks){BYTE b[8];if(!read(at(h.va),b,8)||memcmp(b,h.bytes,8)){log("REFUSED hook bytes");return 0;}}
 HMODULE pinned;if(!GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS|GET_MODULE_HANDLE_EX_FLAG_PIN,(LPCWSTR)&base,&pinned))return 0;
 if(MH_Initialize()!=MH_OK){log("ERROR hook initialize");return 0;}
 for(auto& h:hooks)if(MH_CreateHook((void*)at(h.va),h.detour,h.original)!=MH_OK){log("ERROR create hook");MH_Uninitialize();return 0;}
 if(MH_EnableHook(MH_ALL_HOOKS)!=MH_OK){log("ERROR enable hook; pinned passthrough");return 0;}
 InterlockedExchange(&active,1);
 if(GetPrivateProfileIntW(L"practice",L"timer_trace",0,practice_config)!=0){
  SYSTEMTIME now;GetLocalTime(&now);
  wcscpy(tracepath,practice_config);auto tail=wcsrchr(tracepath,L'\\');
  if(tail&&wcslen(tracepath)+48<MAX_PATH){
   swprintf(tail+1,48,L"chuni-timer-trace-%04u%02u%02u-%02u%02u%02u.tsv",now.wYear,now.wMonth,now.wDay,now.wHour,now.wMinute,now.wSecond);
   InterlockedExchange(&trace_on,1);
   auto writer=CreateThread(nullptr,0,trace_writer,nullptr,0,nullptr);
   if(writer){CloseHandle(writer);log("TRACE timer trace enabled");}else InterlockedExchange(&trace_on,0);
  }
 }
 if(tasoller_enabled)skip_event=CreateEventW(nullptr,FALSE,FALSE,L"Local\\RythmFun.ChuniQOL.TrackSkip");
 InterlockedExchange(&practice_status,1);
 log("READY practice: solo four natural completions, skips preserve allowance; fast native holds enabled by configuration");
 if(tasoller_enabled&&!skip_event)log("ERROR creating launcher FN1 event");
 while(skip_event&&WaitForSingleObject(skip_event,INFINITE)==WAIT_OBJECT_0)
  InterlockedExchange(&skip_requested,(LONG)GetTickCount());
 return 0;
}
}
extern "C" __declspec(dllexport) void __stdcall ChuniEscapeInputFilter(uintptr_t caller,void* wrapper,int* out){
 if(!InterlockedCompareExchange(&active,0,0)||!out||*out!=-1)return;
 Guard guard;
 if(!policy.pending||!policy.consumed||!outer_valid(12)||!normal()||GetTickCount64()-policy.started>120000)return;
 // Result-specific update callers only; they retain native timing and readiness gates.
 const uintptr_t callers[]={0xcfd9fc,0xcfdafc,0xcfdcc7,0xcfdec7,0xcfe2b7};
 unsigned pulse=caller==at(0xceef3b)?32:0;
 for(unsigned i=0;i<5;++i)if(caller==at(callers[i]))pulse=1u<<i;
 if(!pulse)return;
 auto vtable=get((uintptr_t)wrapper);auto available=get(vtable+8);if(!available)return;
 using Available=bool(__thiscall*)(void*);if(!((Available)available)(wrapper))return;
 if(get(at(0x1c20b30))!=25)return;
 *out=caller==at(0xceef3b)?65:25;
 if(!(pulse_mask&pulse)){
  char message[120];snprintf(message,sizeof(message),"RESULT pulse caller=%08lx event=%d",(unsigned long)(caller-base+0x400000),*out);log(message);pulse_mask|=pulse;
 }
}
BOOL WINAPI DllMain(HINSTANCE module,DWORD reason,void*){
 if(reason==DLL_PROCESS_ATTACH){DisableThreadLibraryCalls(module);auto t=CreateThread(nullptr,0,worker,module,0,nullptr);if(t)CloseHandle(t);}
 return TRUE;
}
namespace {
bool supported(){
 const BYTE expected[32]={0x71,0xf8,0xfe,0x2d,0xc8,0xdc,0xf2,0x87,0xe5,0xea,0xa7,0x7a,0xdd,0x22,0xaf,0x11,0x37,0xaa,0x5a,0xa7,0xe7,0x21,0x04,0x9d,0xee,0xfd,0x79,0x89,0x0d,0x3f,0xae,0x6e};
 // Already supported by the installed mod: patched SDHD 2.50, same hook bytes.
 const BYTE patched[32]={0xbf,0x5f,0x17,0x75,0x4a,0x19,0x12,0x10,0xde,0xb5,0x2e,0x68,0x5e,0xe9,0xc2,0x24,0x6e,0xe9,0x07,0x01,0x0a,0x9f,0xec,0x43,0x6c,0xa4,0xb6,0xb7,0x6e,0xef,0x98,0x00};
 wchar_t exe[32768];if(!GetModuleFileNameW(nullptr,exe,32768))return false;
 HANDLE f=CreateFileW(exe,GENERIC_READ,FILE_SHARE_READ,nullptr,OPEN_EXISTING,0,nullptr);if(f==INVALID_HANDLE_VALUE)return false;
 BCRYPT_ALG_HANDLE alg=nullptr;BCRYPT_HASH_HANDLE h=nullptr;BYTE digest[32],buf[65536];DWORD got;
 bool ok=BCryptOpenAlgorithmProvider(&alg,BCRYPT_SHA256_ALGORITHM,nullptr,0)>=0;
 if(ok)ok=BCryptCreateHash(alg,&h,nullptr,0,nullptr,0,0)>=0;
 while(ok){if(!ReadFile(f,buf,sizeof(buf),&got,nullptr)){ok=false;break;}if(!got)break;ok=BCryptHashData(h,buf,got,0)>=0;}
 if(ok)ok=BCryptFinishHash(h,digest,32,0)>=0&&(!memcmp(digest,expected,32)||!memcmp(digest,patched,32)||local_profile::matches(digest));
 if(h)BCryptDestroyHash(h);if(alg)BCryptCloseAlgorithmProvider(alg,0);CloseHandle(f);return ok;
}

}

extern "C" __declspec(dllexport) LONG __cdecl ChuniPracticeStatus(){return InterlockedCompareExchange(&practice_status,0,0);}
