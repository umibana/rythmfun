using System;
using System.Runtime.InteropServices;
namespace RythmFun.Ndx {
    public interface IWindowCloseApi {
        uint CurrentProcess {get;}
        IntPtr Foreground {get;}
        uint Owner(IntPtr window);
        bool PostClose(IntPtr window);
    }
    public static class WindowClose {
        public static void Request() {Request(new NativeApi());}
        public static void Request(IWindowCloseApi api) {
            IntPtr window=api.Foreground;
            if(window==IntPtr.Zero || api.Owner(window)!=api.CurrentProcess)
                throw new InvalidOperationException("The active window does not belong to this game");
            if(!api.PostClose(window))throw new InvalidOperationException("The game window rejected WM_CLOSE");
        }
        sealed class NativeApi : IWindowCloseApi {
            [DllImport("kernel32.dll")] static extern uint GetCurrentProcessId();
            [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
            [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window,out uint pid);
            [DllImport("user32.dll")] static extern int PostMessageW(IntPtr window,uint message,UIntPtr wparam,IntPtr lparam);
            public uint CurrentProcess {get{return GetCurrentProcessId();}}
            public IntPtr Foreground {get{return GetForegroundWindow();}}
            public uint Owner(IntPtr window) {uint pid;GetWindowThreadProcessId(window,out pid);return pid;}
            public bool PostClose(IntPtr window) {return PostMessageW(window,0x0010,UIntPtr.Zero,IntPtr.Zero)!=0;}
        }
    }
}
