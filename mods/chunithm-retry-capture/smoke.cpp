#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <cstdio>
int main(int argc, char** argv) {
    if (argc != 3) return 2;
    if (!SetEnvironmentVariableA("CHUNI_STATE_LOG", argv[2])) return 3;
    auto dll = LoadLibraryA(argv[1]);
    if (!dll) { printf("LoadLibrary failed: %lu\n", GetLastError()); return 4; }
    using Status = LONG(__cdecl*)();
    auto status = reinterpret_cast<Status>(GetProcAddress(dll, "ChuniCaptureStatus"));
    if (!status) return 5;
    for (unsigned i = 0; i < 200 && status() == 0; ++i) Sleep(25);
    if (status() != -1) { printf("Expected refusal, status=%ld\n", status()); return 6; }
    puts("PASS unsupported host refused without enabling gameplay hooks");
    return 0;
}
