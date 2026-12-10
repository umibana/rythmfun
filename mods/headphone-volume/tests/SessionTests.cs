using System;
using System.Diagnostics;
using System.IO;
using RythmFun.Headphones;
class SessionTests {
    static void Check(bool ok,string name){if(!ok)throw new Exception(name);}
    static void Near(float actual,double expected,string name){Check(Math.Abs(actual-expected)<.001,name);}
    static string[] Args(string percent){return new[]{"--session","generic",".",percent,"stop","ready","123"};}
    static void Main() {
        string stopFile=Path.Combine(Path.GetTempPath(),Guid.NewGuid()+".stop");
        var info=new ProcessStartInfo("ping.exe","-n 30 127.0.0.1");info.UseShellExecute=false;info.CreateNoWindow=true;info.RedirectStandardOutput=true;
        using(var parent=Process.Start(info)) {
            try {
                using(var lifetime=new SessionLifetime(parent.Id,stopFile)) {
                    Check(!lifetime.Stopped(),"live captured parent keeps session running");
                    File.WriteAllText(stopFile,"");Check(lifetime.Stopped(),"stop file ends session");File.Delete(stopFile);
                    parent.Kill();parent.WaitForExit();Check(lifetime.Stopped(),"actual captured parent exit ends session");
                }
            } finally {if(!parent.HasExited){parent.Kill();parent.WaitForExit();}if(File.Exists(stopFile))File.Delete(stopFile);}
        }
        Check(SessionOptions.Parse(Args("0")).Gain==0,"zero allowed");
        Check(SessionOptions.Parse(Args("100")).Gain==1,"full base allowed");
        foreach(string value in new[]{"-1","101","50.5","+50"," 50","abc"}) {
            bool bad=false;try{SessionOptions.Parse(Args(value));}catch(ArgumentException){bad=true;}
            Check(bad,"reject invalid percent "+value);
        }
        var fake=new FakeVolume();
        using(var session=new SessionVolume(new Endpoint(fake),.5)) {
            session.Start();Near(fake.Value,-16.0206,"configured base applies before attach");
            session.ApplyNative(.3);Near(fake.Value,-26.47817,"native gain multiplies configured base");
            session.NativeFailure();Near(fake.Value,-26.47817,"native failure cannot restore louder original");
            session.ApplyNative(1);Near(fake.Value,-26.47817,"failed native input stays suspended");
        }
        Near(fake.Value,-10,"stop restores owned original");
        fake=new FakeVolume();
        using(var session=new SessionVolume(new Endpoint(fake),0)) {session.Start();Near(fake.Value,-90,"zero base reaches hardware minimum");}
        Near(fake.Value,-10,"zero base restores original");
        fake=new FakeVolume();
        using(var session=new SessionVolume(new Endpoint(fake),.5)) {
            session.Start();fake.Value=-8;try{session.ApplyNative(.2);}catch(InvalidOperationException){}session.ApplyNative(1);
            Near(fake.Value,-8,"manual override permanently suspends writes");
            Check(session.Suspended,"manual override retains session but disables application");
        }
        Near(fake.Value,-8,"stop preserves manual override");
        fake=new FakeVolume{FailReadNumber=5};
        using(var session=new SessionVolume(new Endpoint(fake),.5)) {
            session.Start();try{session.ApplyNative(.2);}catch(System.Runtime.InteropServices.COMException){}
            Check(fake.Value<-16,"failed native write readback does not restore original while active");
        }
        Near(fake.Value,-10,"readback error restores at session stop if still owned");
        fake=new FakeVolume();int checks=0;bool ready=false;
        using(var session=new SessionVolume(new Endpoint(fake),.5)) {
            bool cancelled=false;
            try{SessionRunner.Run(session,delegate{return ++checks>=2;},delegate{ready=true;},delegate{return null;},delegate{},delegate(string message){});}
            catch(OperationCanceledException){cancelled=true;}
            Check(!ready && cancelled,"stop racing initialization prevents readiness and reports failure");
        }
        fake=new FakeVolume();checks=0;ready=false;int ticks=0;
        using(var session=new SessionVolume(new Endpoint(fake),.5)) {
            SessionRunner.Run(session,delegate{return checks++>=4;},delegate{Near(fake.Value,-16.0206,"base before ready");ready=true;},delegate{ticks++;throw new Exception("native unavailable");},delegate{},delegate(string message){});
            Check(ready && ticks==2,"native startup error keeps retrying until explicit stop");
            Check(fake.Value<=-16,"native error keeps configured ceiling");
        }
        Near(fake.Value,-10,"runner exit restores on disposal");
        fake=new FakeVolume();checks=0;ticks=0;
        using(var session=new SessionVolume(new Endpoint(fake),.5)) {
            SessionRunner.Run(session,delegate{return checks++>=8;},delegate{},delegate {
                ticks++;if(ticks==2)return .3;throw new Exception("transient or lost native setting");
            },delegate{},delegate(string message){});
            Check(ticks==3,"startup read retries, then first post-ready read failure suspends");
            Near(fake.Value,-26.47817,"post-ready read failure holds last safe attenuation");
        }
        fake=new FakeVolume();checks=0;ticks=0;
        using(var session=new SessionVolume(new Endpoint(fake),.5)) {
            SessionRunner.Run(session,delegate{return checks++>=6;},delegate{},delegate {
                ticks++;fake.Value=-8;throw new Exception("native not ready");
            },delegate{},delegate(string message){});
            Check(ticks==1 && session.Suspended,"manual override during native startup permanently suspends");
            Near(fake.Value,-8,"native retry never overwrites manual change");
        }
        fake=new FakeVolume();checks=0;ticks=0;bool changedLogged=false;
        using(var session=new SessionVolume(new Endpoint(fake),.5)) {
            SessionRunner.Run(session,delegate{return checks++>=6;},delegate{},delegate{ticks++;return .3;},delegate{},
                delegate(string message){if(message.Contains("output device changed"))changedLogged=true;},delegate{return false;});
            Check(ticks==0 && session.Suspended && changedLogged,"default output change logs and suspends native updates");
            Near(fake.Value,-16.0206,"default output change holds captured endpoint until stop");
        }
        Near(fake.Value,-10,"captured endpoint restored only after session stop");
        Console.WriteLine("PASS: session CLI, readiness race, native base, read failure, manual override and stop lifecycle; no real volume writes");
    }
}
