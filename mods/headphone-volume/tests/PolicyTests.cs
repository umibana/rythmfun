using System;
using RythmFun.Headphones;
class PolicyTests {
    static void Check(bool ok, string name) { if(!ok) throw new Exception(name); }
    static void Main() {
        Check(Math.Abs(Policy.TargetDb(-10, .5, -90) - (-16.0206)) < .001, "half amplitude is -6dB");
        Check(Policy.TargetDb(-10, 1, -90)==-10, "maximum preserves starting volume");
        Check(Policy.TargetDb(-10, 0, -90)==-90, "zero reaches hardware minimum");
        Check(Policy.TargetDb(-10, .000001, -90)==-90, "clamp hardware floor");
        Check(Policy.TargetDb(-10, 4, -90)==-10, "never exceed initial ceiling");
        Check(!Policy.ValidChuni(float.NaN) && !Policy.ValidChuni(float.PositiveInfinity), "reject nonfinite game memory");
        Check(!Policy.ValidChuni(-1) && !Policy.ValidChuni(1), "reject uninitialized/out-of-range AISAC");
        Check(Policy.ValidChuni(0) && Policy.ValidChuni(.6f), "accept native range");
        Check(Policy.Owns(-20,-20.01f) && !Policy.Owns(-20,-18), "manual volume change releases ownership");
        double last=-1;
        for(int i=0;i<=30;i++) { var gain=Policy.SdvxGain(i); Check(gain>=last && gain<=1,"SDVX monotonic gain");last=gain; }
        Check(Policy.SdvxGain(0)==0 && Policy.SdvxGain(30)==1,"SDVX endpoints");
        Check(Math.Abs(Policy.SdvxGain(20)-Math.Pow(10,-9.0/20))<1e-8,"native SDVX dB table");
        bool rejected=false;try{Policy.SdvxGain(31);}catch(ArgumentOutOfRangeException){rejected=true;}
        Check(rejected,"invalid SDVX byte rejected");
        Console.WriteLine("PASS: volume conversion, limits, invalid memory and manual ownership");
    }
}
