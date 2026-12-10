param([string[]]$Executables=@(
    (Join-Path $PSScriptRoot '..\target\release\rythmfunlauncher.exe'),
    (Join-Path $PSScriptRoot '..\target\standalone\rythmfunlauncher.exe')
))
$ErrorActionPreference='Stop'
if (-not ('LauncherManifestProbe' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Text;
public static class LauncherManifestProbe {
    [StructLayout(LayoutKind.Sequential)] struct ActivationContext {
        public uint size,flags; public IntPtr source; public ushort architecture,language;
        public IntPtr directory,resource,application,module;
    }
    [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)] static extern IntPtr CreateActCtxW(ref ActivationContext context);
    [DllImport("kernel32.dll")] static extern void ReleaseActCtx(IntPtr context);
    [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)] static extern IntPtr LoadLibraryEx(string path,IntPtr file,uint flags);
    [DllImport("kernel32.dll",SetLastError=true)] static extern IntPtr FindResource(IntPtr module,IntPtr name,IntPtr type);
    [DllImport("kernel32.dll",SetLastError=true)] static extern IntPtr LoadResource(IntPtr module,IntPtr resource);
    [DllImport("kernel32.dll")] static extern IntPtr LockResource(IntPtr resource);
    [DllImport("kernel32.dll")] static extern uint SizeofResource(IntPtr module,IntPtr resource);
    [DllImport("kernel32.dll")] static extern bool FreeLibrary(IntPtr module);
    public static void ValidateActivation(string path) {
        IntPtr source=Marshal.StringToHGlobalUni(path);
        try {
            var value=new ActivationContext {size=(uint)Marshal.SizeOf(typeof(ActivationContext)),flags=8,source=source,resource=new IntPtr(1)};
            IntPtr context=CreateActCtxW(ref value);
            if(context==new IntPtr(-1))throw new Win32Exception(Marshal.GetLastWin32Error(),"Windows rejected the application manifest: "+path);
            ReleaseActCtx(context);
        } finally {Marshal.FreeHGlobal(source);}
    }
    public static string Read(string path) {
        IntPtr module=LoadLibraryEx(path,IntPtr.Zero,2);
        if(module==IntPtr.Zero)throw new Win32Exception(Marshal.GetLastWin32Error());
        try {
            IntPtr resource=FindResource(module,new IntPtr(1),new IntPtr(24));
            if(resource==IntPtr.Zero)throw new Exception("Executable has no application manifest: "+path);
            byte[] data=new byte[SizeofResource(module,resource)];
            Marshal.Copy(LockResource(LoadResource(module,resource)),data,0,data.Length);
            return Encoding.UTF8.GetString(data).TrimEnd('\0');
        } finally {FreeLibrary(module);}
    }
}
'@
}
foreach($file in $Executables) {
    $resolved=(Resolve-Path -LiteralPath $file).Path
    [LauncherManifestProbe]::ValidateActivation($resolved)
    # The resource compiler pads the XML with whitespace. Windows accepts this;
    # normalize it for XmlDocument, whose declaration parser is stricter.
    [xml]$manifest=([LauncherManifestProbe]::Read($resolved)).TrimStart()
    $level=$manifest.SelectSingleNode("//*[local-name()='requestedExecutionLevel']")
    if(-not $level -or $level.level -ne 'requireAdministrator' -or $level.uiAccess -ne 'false') {
        throw "Launcher must request administrator so SendInput can reach elevated games: $resolved (actual: $($level.level))"
    }
    $controls=$manifest.SelectSingleNode("//*[local-name()='assemblyIdentity' and @name='Microsoft.Windows.Common-Controls' and @version='6.0.0.0']")
    if(-not $controls){throw "Common Controls v6 missing: $resolved"}
    Write-Output "PASS: administrator startup and Common Controls v6 in $resolved"
}
