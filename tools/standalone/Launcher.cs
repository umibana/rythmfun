using System;
using System.Diagnostics;
using System.IO;
using System.Reflection;
using System.Security.Cryptography;
using System.Threading;
using System.Windows.Forms;

// A single desktop executable, with the native app and its WebView loader
// embedded. Versioned application-data folders permit updates without DLLs
// or backup executables beside the user's desktop launcher.
static class Standalone {
    static byte[] Resource(string name) {
        using(var input=Assembly.GetExecutingAssembly().GetManifestResourceStream(name)) {
            if(input==null)throw new FileNotFoundException("Missing application resource: "+name);
            using(var output=new MemoryStream()){input.CopyTo(output);return output.ToArray();}
        }
    }
    static string Digest(byte[] value) {
        using(var sha=SHA256.Create())return BitConverter.ToString(sha.ComputeHash(value)).Replace("-", "").ToLowerInvariant();
    }
    static void Extract(string path,byte[] value) {
        if(File.Exists(path) && Digest(File.ReadAllBytes(path))==Digest(value))return;
        string temporary=path+"."+Guid.NewGuid().ToString("N")+".tmp";
        try {
            File.WriteAllBytes(temporary,value);
            if(File.Exists(path))File.Replace(temporary,path,null);else File.Move(temporary,path);
        } finally {if(File.Exists(temporary))File.Delete(temporary);}
    }
    internal static string Prepare(string root,byte[] executable,byte[] loader) {
        string folder=Path.Combine(root,Digest(executable)+"-"+Digest(loader).Substring(0,12));
        Directory.CreateDirectory(folder);
        Extract(Path.Combine(folder,"rythmfunlauncher.exe"),executable);
        Extract(Path.Combine(folder,"WebView2Loader.dll"),loader);
        return Path.Combine(folder,"rythmfunlauncher.exe");
    }
    [STAThread] static int Main() {
        try {
            string executable;
            using(var mutex=new Mutex(false,@"Local\RythmFun.Standalone.Extract")) {
                bool acquired=false;
                try {
                    try{acquired=mutex.WaitOne(TimeSpan.FromSeconds(20));}catch(AbandonedMutexException){acquired=true;}
                    if(!acquired)throw new IOException("El lanzador está preparando otra instancia. Inténtalo nuevamente.");
                    executable=Prepare(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"com.hans.rythmfunlauncher","standalone"),Resource("application.exe"),Resource("WebView2Loader.dll"));
                } finally {if(acquired)mutex.ReleaseMutex();}
            }
            Process.Start(new ProcessStartInfo(executable){WorkingDirectory=Path.GetDirectoryName(executable),UseShellExecute=false});
            return 0;
        } catch(Exception e) {
            MessageBox.Show("No se pudo abrir Rythm Fun.\n\n"+e.Message,"Rythm Fun",MessageBoxButtons.OK,MessageBoxIcon.Error);
            return 1;
        }
    }
}
