using System;
using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Threading;

namespace RythmFun.Headphones {
    sealed class Profile {
        public string ProcessName,ModulePath,Hash;
        public long Rva;
        public double[] ChuniGain;
        public static Profile Load(string game,string root) {
            var p=new Profile();
            if(game=="chuni") {
                p.ProcessName="chusanApp";p.ModulePath=Path.Combine(root,"chusanApp.exe");
                p.Hash="bf5f17754a191210deb52e685ee9c2246ee907010a9fec436ca4b6b76eef9800";p.Rva=0x181cb18;
                p.ChuniGain=ReadChuniTable(Path.GetFullPath(Path.Combine(root,@"..\data\db\PlayOptionHeadphoneTableRecord.bin")));
            } else if(game=="sdvx") {
                p.ProcessName="spice64";p.ModulePath=Path.Combine(root,@"modules\soundvoltex.dll");
                p.Hash="c2d1b5e08953994dd5fe658d8a574ea74db625103f5ea4eb53e72038b95d0b83";p.Rva=0xb932a6;
            } else throw new ArgumentException("Use chuni or sdvx");
            using(var sha=SHA256.Create())using(var file=File.OpenRead(p.ModulePath)) {
                var hash=BitConverter.ToString(sha.ComputeHash(file)).Replace("-", "").ToLowerInvariant();
                if(hash!=p.Hash)throw new InvalidDataException("Unsupported game binary hash; volume bridge disabled");
            }
            return p;
        }
        static double[] ReadChuniTable(string path) {
            // Exact installed table, not a guessed linear slider curve.
            var bytes=File.ReadAllBytes(path);
            using(var hash=SHA256.Create()) {
                var actual=BitConverter.ToString(hash.ComputeHash(bytes)).Replace("-", "").ToLowerInvariant();
                if(actual!=ChuniTableHash)throw new InvalidDataException("Unsupported headphone table");
            }
            var gains=new double[61];
            using(var r=new BinaryReader(new MemoryStream(bytes))) {
                if(r.ReadInt32()!=61)throw new InvalidDataException("Expected 61 headphone levels");
                for(int i=0;i<61;i++) {
                    if(r.ReadInt32()!=i)throw new InvalidDataException("Headphone table order");
                    for(int s=0;s<2;s++){int n=r.ReadInt32();if(n<0 || n>64)throw new InvalidDataException("String length");if(r.ReadBytes(n).Length!=n)throw new EndOfStreamException();}
                    double control=r.ReadDouble();r.ReadInt32();int level=r.ReadInt32();r.ReadInt32();double gain=r.ReadDouble();
                    if(level!=i || Math.Abs(control-i*.01)>.00001 || gain<=0 || gain>1 || (i>0 && gain<gains[i-1]))throw new InvalidDataException("Invalid headphone curve");
                    gains[i]=gain;
                }
                if(r.BaseStream.Position!=bytes.Length)throw new InvalidDataException("Trailing table data");
            }
            return gains;
        }
        public const string ChuniTableHash="22a703370b6462494adb6f8d679fa701d8fdfdb731a97bfbdb403e503b744e26";
        public double ReadGain(IntPtr handle,long address) { return ReadGain(handle,address,true); }
        public double ReadGain(IntPtr handle,long address,bool standalone) {
            int count=ChuniGain==null?1:4;var data=new byte[count];IntPtr read;
            if(!Native.ReadProcessMemory(handle,new IntPtr(address),data,count,out read) || read.ToInt64()!=count)throw new IOException("Cannot read native headphone setting");
            if(ChuniGain==null)return Policy.SdvxGain(data[0]);
            float value=BitConverter.ToSingle(data,0);
            if(!Policy.ValidChuni(value))throw new InvalidDataException("Headphone AISAC not ready");
            // The game also smooths AISAC changes between discrete UI levels.
            double position=Math.Min(60,value*100);int level=(int)Math.Floor(position);
            // Chunithm is louder than the other games on this PC. Keep its native
            // slider curve, with a session-only -6.02 dB base (half amplitude).
            // Launcher sessions supply their own configured base separately.
            return (standalone?.5:1)*(level>=60?ChuniGain[60]:ChuniGain[level]+(ChuniGain[level+1]-ChuniGain[level])*(position-level));
        }
    }

    static class Native {
        [DllImport("kernel32.dll",SetLastError=true)] public static extern IntPtr OpenProcess(uint access,bool inherit,int pid);
        [DllImport("kernel32.dll",SetLastError=true)] [return:MarshalAs(UnmanagedType.Bool)]
        public static extern bool ReadProcessMemory(IntPtr process,IntPtr address,byte[] bytes,int size,out IntPtr read);
        [DllImport("kernel32.dll")] public static extern bool CloseHandle(IntPtr handle);
    }

    [ComImport,Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class MMDeviceEnumerator {}
    [ComImport,Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IMMDeviceEnumerator {
        void EnumAudioEndpoints(int flow,uint state,out IntPtr devices);
        void GetDefaultAudioEndpoint(int flow,int role,out IMMDevice device);
    }
    [ComImport,Guid("D666063F-1587-4E43-81F1-B948E807363F"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IMMDevice {
        void Activate(ref Guid iid,uint context,IntPtr parameters,[MarshalAs(UnmanagedType.IUnknown)]out object instance);
        void OpenPropertyStore(uint mode,out IntPtr properties);
        void GetId([MarshalAs(UnmanagedType.LPWStr)]out string id);
    }
    [ComImport,Guid("5CDF2C82-841E-4546-9722-0CF74078229A"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IAudioEndpointVolume {
        void RegisterControlChangeNotify(IntPtr callback);void UnregisterControlChangeNotify(IntPtr callback);
        void GetChannelCount(out uint count);
        void SetMasterVolumeLevel(float db,ref Guid context);void SetMasterVolumeLevelScalar(float level,ref Guid context);
        void GetMasterVolumeLevel(out float db);void GetMasterVolumeLevelScalar(out float level);
        void SetChannelVolumeLevel(uint channel,float db,ref Guid context);void SetChannelVolumeLevelScalar(uint channel,float level,ref Guid context);
        void GetChannelVolumeLevel(uint channel,out float db);void GetChannelVolumeLevelScalar(uint channel,out float level);
        void SetMute([MarshalAs(UnmanagedType.Bool)]bool muted,ref Guid context);void GetMute([MarshalAs(UnmanagedType.Bool)]out bool muted);
        void GetVolumeStepInfo(out uint step,out uint total);void VolumeStepUp(ref Guid context);void VolumeStepDown(ref Guid context);
        void QueryHardwareSupport(out uint mask);void GetVolumeRange(out float min,out float max,out float increment);
    }
    sealed class Endpoint:IDisposable {
        IAudioEndpointVolume volume;
        Guid context=new Guid("f674f2b9-7c95-4b18-9108-14b1800bcd81");
        public readonly float Baseline,Minimum;
        public readonly string Id;
        float last,requested;
        bool written;
        public Endpoint() {
            var enumerator=(IMMDeviceEnumerator)new MMDeviceEnumerator();IMMDevice device=null;
            try {
                enumerator.GetDefaultAudioEndpoint(0,1,out device);device.GetId(out Id);
                object instance;var iid=typeof(IAudioEndpointVolume).GUID;device.Activate(ref iid,23,IntPtr.Zero,out instance);volume=(IAudioEndpointVolume)instance;
                uint hardware;volume.QueryHardwareSupport(out hardware);
                if((hardware&1)==0)throw new NotSupportedException("Default output has no hardware volume support for exclusive audio");
                volume.GetMasterVolumeLevel(out Baseline);float maximum,step;volume.GetVolumeRange(out Minimum,out maximum,out step);
            } catch { if(volume!=null){Marshal.ReleaseComObject(volume);volume=null;}throw; }
            finally { if(device!=null)Marshal.ReleaseComObject(device);Marshal.ReleaseComObject(enumerator); }
        }
        internal Endpoint(IAudioEndpointVolume testVolume) {
            volume=testVolume;Id="test";
            volume.GetMasterVolumeLevel(out Baseline);float maximum,step;volume.GetVolumeRange(out Minimum,out maximum,out step);
        }
        public bool IsDefault() {
            var enumerator=(IMMDeviceEnumerator)new MMDeviceEnumerator();IMMDevice device=null;
            try {string id;enumerator.GetDefaultAudioEndpoint(0,1,out device);device.GetId(out id);return id==Id;}
            finally {if(device!=null)Marshal.ReleaseComObject(device);Marshal.ReleaseComObject(enumerator);}
        }
        public void Apply(double gain) { Apply(gain,true); }
        public void Apply(double gain,bool restoreOnReadbackFailure) {
            float current;volume.GetMasterVolumeLevel(out current);
            if(!Policy.Owns(current,written?last:Baseline)){written=false;throw new InvalidOperationException("Manual Windows volume change: bridge stopped, user volume preserved");}
            float target=(float)Policy.TargetDb(Baseline,gain,Minimum);
            if(!written || Math.Abs(target-requested)>.001f) {
                volume.SetMasterVolumeLevel(target,ref context);
                // Mark the successful write before readback; an error must still restore.
                written=true;requested=target;last=target;
                try{volume.GetMasterVolumeLevel(out last);}
                catch {
                    if(restoreOnReadbackFailure)try{volume.SetMasterVolumeLevel(Baseline,ref context);written=false;}catch{}
                    throw;
                }
            }
        }
        public void Dispose() {
            if(volume==null)return;
            try {float current;volume.GetMasterVolumeLevel(out current);if(written && Policy.Owns(current,last))volume.SetMasterVolumeLevel(Baseline,ref context);}
            finally {if(Marshal.IsComObject(volume))Marshal.ReleaseComObject(volume);volume=null;}
        }
    }

    sealed class SessionOptions {
        public string Profile,Root,StopFile,ReadyFile;
        public int ParentPid;
        public double Gain;
        public static SessionOptions Parse(string[] args) {
            int percent,pid;
            if(args.Length!=7 || args[0]!="--session" || (args[1]!="chuni" && args[1]!="sdvx" && args[1]!="generic") ||
               !int.TryParse(args[3],System.Globalization.NumberStyles.None,System.Globalization.CultureInfo.InvariantCulture,out percent) || percent>100 ||
               !int.TryParse(args[6],System.Globalization.NumberStyles.None,System.Globalization.CultureInfo.InvariantCulture,out pid) || pid<=0)
                throw new ArgumentException("Use --session <chuni|sdvx|generic> <root> <percent 0..100> <stop-file> <ready-file> <parent-pid>");
            return new SessionOptions{Profile=args[1],Root=Path.GetFullPath(args[2]),Gain=percent/100.0,StopFile=Path.GetFullPath(args[4]),ReadyFile=Path.GetFullPath(args[5]),ParentPid=pid};
        }
    }

    sealed class SessionLifetime:IDisposable {
        readonly Process parent;
        readonly string stopFile;
        public SessionLifetime(int pid,string stopFile) {
            this.stopFile=stopFile;
            parent=Process.GetProcessById(pid);
            try {IntPtr handle=parent.Handle;}catch{parent.Dispose();throw;}
        }
        public bool Stopped(){return File.Exists(stopFile) || parent.HasExited;}
        public void Dispose(){parent.Dispose();}
    }

    // Own the captured endpoint until the launcher ends the session, even when
    // native reads or manual overrides suspend further application.
    sealed class SessionVolume:IDisposable {
        readonly Endpoint endpoint;
        readonly double baseGain;
        double currentGain;
        public bool Suspended {get;private set;}
        public SessionVolume(Endpoint endpoint,double gain){this.endpoint=endpoint;baseGain=gain;currentGain=gain;}
        public bool IsDefault(){return endpoint.IsDefault();}
        public void Start(){endpoint.Apply(baseGain,false);}
        public void ApplyNative(double gain){if(Suspended)return;currentGain=baseGain*gain;Hold();}
        public void Hold(){if(Suspended)return;try{endpoint.Apply(currentGain,false);}catch{Suspended=true;throw;}}
        public void NativeFailure(){Suspended=true;}
        public void Dispose(){endpoint.Dispose();}
    }

    static class SessionRunner {
        public static void Run(SessionVolume session,Func<bool> stopped,Action ready,Func<double?> readGain,Action wait,Action<string> log,Func<bool> isDefault=null) {
            if(stopped())throw new OperationCanceledException("Session ended before initialization");
            session.Start();
            if(stopped())throw new OperationCanceledException("Session ended before readiness");
            ready();
            bool nativeReady=false,waitingLogged=false;int ticks=0;
            while(!stopped()) {
                if(!session.Suspended && isDefault!=null && ticks++%10==0)try {
                    if(!isDefault()){session.NativeFailure();log("HOLD output device changed; captured endpoint retained until session stop");}
                } catch(Exception e) {
                    session.NativeFailure();log("HOLD cannot check output device until session stop: "+e.Message);
                }
                if(!session.Suspended) {
                    double? gain=null;
                    try {gain=readGain();}
                    catch(Exception e) {
                        if(nativeReady){session.NativeFailure();log("HOLD native setting became unreadable until session stop: "+e.Message);}
                        else if(!waitingLogged){waitingLogged=true;log("WAIT native audio setting; configured base retained: "+e.Message);}
                    }
                    if(!session.Suspended)try {
                        if(gain.HasValue){session.ApplyNative(gain.Value);nativeReady=true;}else session.Hold();
                    } catch(Exception e) {
                        session.NativeFailure();log("HOLD endpoint volume updates suspended until session stop: "+e.Message);
                    }
                }
                wait();
            }
        }
    }

    sealed class SessionNative:IDisposable {
        readonly Profile profile;
        Process process;
        IntPtr handle;
        long address;
        public SessionNative(Profile profile){this.profile=profile;}
        public double? Read() {
            if(profile==null)return null;
            if(process!=null) {
                if(process.HasExited)return null;
                return profile.ReadGain(handle,address,false);
            }
            foreach(var candidate in Process.GetProcessesByName(profile.ProcessName)) {
                bool retained=false;
                try {
                    foreach(ProcessModule module in candidate.Modules) {
                        if(!string.Equals(Path.GetFullPath(module.FileName),Path.GetFullPath(profile.ModulePath),StringComparison.OrdinalIgnoreCase))continue;
                        handle=Native.OpenProcess(0x1010,false,candidate.Id);
                        if(handle==IntPtr.Zero)throw new IOException("Cannot open native game for reading");
                        address=module.BaseAddress.ToInt64()+profile.Rva;process=candidate;retained=true;
                        return profile.ReadGain(handle,address,false);
                    }
                } catch(System.ComponentModel.Win32Exception) { }
                catch(InvalidOperationException) {if(!candidate.HasExited)throw;}
                finally{if(!retained)candidate.Dispose();}
            }
            return null;
        }
        public void Dispose(){if(handle!=IntPtr.Zero)Native.CloseHandle(handle);if(process!=null)process.Dispose();}
    }

    static class Bridge {
        static readonly string Root=AppDomain.CurrentDomain.BaseDirectory;
        static void Log(string value) {try{File.AppendAllText(Path.Combine(Root,"RythmFun-HeadphoneVolume.log"),DateTime.Now.ToString("s")+" "+value+Environment.NewLine);}catch{}}
        [MTAThread] static int Main(string[] args) {
            try {
                if(args.Length>0 && args[0]=="--session")return RunSession(SessionOptions.Parse(args));
                if(args.Length==1 && args[0]=="--diagnose") {
                    using(var endpoint=new Endpoint())Log("DIAGNOSTIC read only: hardware volume supported; baseline dB="+endpoint.Baseline+" minimum dB="+endpoint.Minimum+" id="+endpoint.Id);
                    return 0;
                }
                if(args.Length!=1)throw new ArgumentException("Use chuni, sdvx or --diagnose");
                using(var mutex=new Mutex(false,@"Local\RythmFun.HeadphoneVolume")) {
                    bool acquired=false;
                    try {
                        try{acquired=mutex.WaitOne(0);}catch(AbandonedMutexException){acquired=true;}
                        if(!acquired){Log("Another volume bridge is active; stopping");return 0;}
                        var profile=Profile.Load(args[0],Root);Log("WAIT "+args[0]+" verified binary and native curve");
                        return Run(profile);
                    } finally {if(acquired)mutex.ReleaseMutex();}
                }
            } catch(Exception e){Log("STOP "+e.Message);return 1;}
        }
        static int RunSession(SessionOptions options) {
            using(var mutex=new Mutex(false,@"Local\RythmFun.HeadphoneVolume")) {
                bool acquired=false;
                try {
                    try{acquired=mutex.WaitOne(0);}catch(AbandonedMutexException){acquired=true;}
                    if(!acquired)throw new InvalidOperationException("Another volume bridge owns the session");
                    // Keep the actual parent handle, so PID reuse cannot prolong a session.
                    using(var lifetime=new SessionLifetime(options.ParentPid,options.StopFile)) {
                        Func<bool> stopped=lifetime.Stopped;
                        if(stopped())throw new OperationCanceledException("Session already stopped");
                        var profile=options.Profile=="generic"?null:Profile.Load(options.Profile,options.Root);
                        using(var native=new SessionNative(profile))
                        using(var session=new SessionVolume(new Endpoint(),options.Gain)) {
                            try {
                                SessionRunner.Run(session,stopped,delegate {
                                    if(stopped())throw new OperationCanceledException("Session stopped before readiness");
                                    using(var ready=new FileStream(options.ReadyFile,FileMode.CreateNew,FileAccess.Write,FileShare.Read)) {ready.WriteByte(1);ready.Flush(true);}
                                    if(stopped()){File.Delete(options.ReadyFile);throw new OperationCanceledException("Session stopped during readiness");}
                                    Log("READY launcher session "+options.Profile+" base="+options.Gain);
                                },native.Read,delegate{Thread.Sleep(100);},Log,session.IsDefault);
                            } finally {try{File.Delete(options.ReadyFile);}catch{}}
                        }
                    }
                    Log("EXIT launcher session stopped; restored owned volume");return 0;
                } finally {if(acquired)mutex.ReleaseMutex();}
            }
        }
        static int Run(Profile profile) {
            var deadline=DateTime.UtcNow.AddMinutes(3);
            while(DateTime.UtcNow<deadline) {
                foreach(var process in Process.GetProcessesByName(profile.ProcessName))using(process) {
                    try {
                        foreach(ProcessModule module in process.Modules) {
                            if(!string.Equals(Path.GetFullPath(module.FileName),Path.GetFullPath(profile.ModulePath),StringComparison.OrdinalIgnoreCase))continue;
                            // Only read permissions; never write or inject into the game.
                            var handle=Native.OpenProcess(0x1010,false,process.Id);
                            if(handle==IntPtr.Zero)throw new IOException("Cannot open game for reading");
                            try{return Follow(profile,process,handle,module.BaseAddress.ToInt64()+profile.Rva);}
                            finally{Native.CloseHandle(handle);}
                        }
                    } catch(System.ComponentModel.Win32Exception) { }
                    catch(InvalidOperationException) {if(!process.HasExited)throw;}
                }
                Thread.Sleep(250);
            }
            Log("STOP game startup timeout; volume unchanged");return 1;
        }
        static int Follow(Profile profile,Process process,IntPtr handle,long address) {
            Log("ATTACHED pid="+process.Id+" read only");
            Endpoint endpoint=null;double previous=-1;int stable=0,ticks=0;bool waitingLogged=false;
            try {
                while(!process.HasExited) {
                    double gain;
                    try{gain=profile.ReadGain(handle,address);}
                    catch(Exception e) {
                        if(endpoint!=null){Log("STOP game setting became unreadable: "+e.Message);return 1;}
                        // Startup can precede native audio initialization. Once active,
                        // a read failure is terminal so we never recapture a user override.
                        if(!waitingLogged){Log("WAIT native audio setting: "+e.Message);waitingLogged=true;}
                        stable=0;previous=-1;Thread.Sleep(100);continue;
                    }
                    stable=Math.Abs(previous-gain)<.000001?stable+1:0;
                    if(stable>=2) {
                        if(endpoint==null){endpoint=new Endpoint();Log("ACTIVE ceiling dB="+endpoint.Baseline);}
                        if(ticks++%10==0 && !endpoint.IsDefault()){Log("STOP output device changed");return 0;}
                        endpoint.Apply(gain);
                    }
                    previous=gain;Thread.Sleep(100);
                }
                Log("EXIT game closed; restoring owned volume");return 0;
            } finally {if(endpoint!=null)endpoint.Dispose();}
        }
    }
}
