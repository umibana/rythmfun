#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <cstdio>
int main(int argc,char** argv){
 if(argc!=2)return 2;
 auto dll=LoadLibraryA(argv[1]);if(!dll){printf("LoadLibrary failed: %lu\n",GetLastError());return 3;}
 using Status=LONG(__cdecl*)();auto status=(Status)GetProcAddress(dll,"ChuniPracticeStatus");if(!status)return 4;
 for(unsigned i=0;i<200&&status()==0;++i)Sleep(25);
 if(status()!=-1){printf("Expected refused status, got %ld\n",status());return 5;}
 puts("PASS unsupported executable refused before installing any game hooks");
}
