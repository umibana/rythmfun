using System;
using System.Runtime.InteropServices;
using RythmFun.Headphones;
sealed class FakeVolume:IAudioEndpointVolume {
    public float Value=-10;public int Writes,Reads,FailReadNumber=-1;public bool Quantize;
    public void GetMasterVolumeLevel(out float value){if(++Reads==FailReadNumber)throw new COMException("Simulated readback failure");value=Value;}
    public void SetMasterVolumeLevel(float db,ref Guid context){Value=Quantize?(float)(Math.Round(db*2)/2):db;Writes++;}
    public void GetVolumeRange(out float min,out float max,out float step){min=-90;max=0;step=.5f;}
    public void RegisterControlChangeNotify(IntPtr p){}public void UnregisterControlChangeNotify(IntPtr p){}
    public void GetChannelCount(out uint count){count=2;}
    public void SetMasterVolumeLevelScalar(float v,ref Guid g){throw new Exception("Unexpected scalar write");}
    public void GetMasterVolumeLevelScalar(out float v){v=0;}
    public void SetChannelVolumeLevel(uint c,float v,ref Guid g){throw new Exception();}
    public void SetChannelVolumeLevelScalar(uint c,float v,ref Guid g){throw new Exception();}
    public void GetChannelVolumeLevel(uint c,out float v){v=0;}
    public void GetChannelVolumeLevelScalar(uint c,out float v){v=0;}
    public void SetMute(bool m,ref Guid g){throw new Exception("Mute must not change");}
    public void GetMute(out bool m){m=false;}
    public void GetVolumeStepInfo(out uint s,out uint t){s=0;t=100;}
    public void VolumeStepUp(ref Guid g){throw new Exception();}public void VolumeStepDown(ref Guid g){throw new Exception();}
    public void QueryHardwareSupport(out uint mask){mask=3;}
}
class EndpointTests {
    static void Check(bool value,string name){if(!value)throw new Exception(name);}
    static void Main() {
        var fake=new FakeVolume();
        using(var endpoint=new Endpoint(fake)){endpoint.Apply(.5);Check(fake.Value<-10,"attenuated");}
        Check(fake.Value==-10,"restore initial volume on normal exit");
        fake=new FakeVolume();
        using(var endpoint=new Endpoint(fake)) {
            fake.Value=-8;bool stopped=false;try{endpoint.Apply(.5);}catch(InvalidOperationException){stopped=true;}
            Check(stopped && fake.Writes==0,"manual change before first write stops bridge");
        }
        Check(fake.Value==-8,"preserve first-write override");
        fake=new FakeVolume();
        using(var endpoint=new Endpoint(fake)) {
            endpoint.Apply(.5);fake.Value=-8;bool stopped=false;
            try{endpoint.Apply(.3);}catch(InvalidOperationException){stopped=true;}
            Check(stopped,"manual change after own write stops bridge");
        }
        Check(fake.Value==-8,"preserve manual volume on disposal");
        fake=new FakeVolume();
        using(var endpoint=new Endpoint(fake)) {endpoint.Apply(.5);fake.Value=-8;}
        Check(fake.Value==-8,"read failure/game exit disposal does not overwrite user change");
        fake=new FakeVolume{FailReadNumber=3};
        using(var endpoint=new Endpoint(fake)) {
            bool failed=false;try{endpoint.Apply(.5);}catch(COMException){failed=true;}
            Check(failed,"readback failure propagated");
            Check(fake.Value==-10,"successful write followed by failed readback restores immediately");
        }
        fake=new FakeVolume{Quantize=true};
        using(var endpoint=new Endpoint(fake)) {
            endpoint.Apply(.51);for(int i=0;i<10;i++)endpoint.Apply(.51);
            Check(fake.Writes==1,"quantized hardware does not receive redundant writes");
        }
        Check(fake.Value==-10,"quantized hardware restores");
        Console.WriteLine("PASS: fake-endpoint restore, manual overrides, failed readback and quantization; no real volume writes");
    }
}
