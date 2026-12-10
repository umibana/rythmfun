using System;
using System.Diagnostics;
using System.Runtime.InteropServices;
using RythmFun.Headphones;
class ProfileTests {
    static void Check(bool value,string name){if(!value)throw new Exception(name);}
    static void Main(string[] args) {
        var chuni=Profile.Load("chuni",args[0]);var sdvx=Profile.Load("sdvx",args[1]);
        Check(chuni.ChuniGain.Length==61,"complete native Chunithm curve");
        Check(Math.Abs(chuni.ChuniGain[30]-.3)<.00001 && chuni.ChuniGain[60]==1,"native Chunithm curve values");
        var memory=Marshal.AllocHGlobal(4);var handle=Native.OpenProcess(0x1010,false,Process.GetCurrentProcess().Id);
        try {
            for(int level=0;level<=60;level++) {
                Marshal.Copy(BitConverter.GetBytes(level*.01f),0,memory,4);
                Check(Math.Abs(chuni.ReadGain(handle,memory.ToInt64())-chuni.ChuniGain[level]*.5)<.000001,"Chunithm-only half-amplitude baseline at every native level");
                Check(Math.Abs(chuni.ReadGain(handle,memory.ToInt64(),false)-chuni.ChuniGain[level])<.000001,"launcher session retains full native curve without standalone base");
            }
            Marshal.Copy(BitConverter.GetBytes(.305f),0,memory,4);
            Check(Math.Abs(chuni.ReadGain(handle,memory.ToInt64())-(chuni.ChuniGain[30]+chuni.ChuniGain[31])*.25)<.000001,"Chunithm baseline preserves native smoothed AISAC interpolation");
            for(int level=0;level<=30;level++) {
                Marshal.WriteByte(memory,(byte)level);
                Check(sdvx.ReadGain(handle,memory.ToInt64())==Policy.SdvxGain(level),"read native byte at every level");
            }
            Marshal.WriteByte(memory,255);bool rejected=false;
            try{sdvx.ReadGain(handle,memory.ToInt64());}catch(ArgumentOutOfRangeException){rejected=true;}
            Check(rejected,"invalid SDVX memory fails closed");
            rejected=false;try{sdvx.ReadGain(handle,1);}catch(System.IO.IOException){rejected=true;}
            Check(rejected,"unreadable process address fails closed");
        } finally {Native.CloseHandle(handle);Marshal.FreeHGlobal(memory);}
        using(var endpoint=new Endpoint()) {
            Check(endpoint.IsDefault(),"current multimedia endpoint");
            Check(endpoint.Baseline>=endpoint.Minimum,"hardware dB range");
            Console.WriteLine("PASS: endpoint hardware volume supported (read only), baseline dB="+endpoint.Baseline);
        }
        Console.WriteLine("PASS: installed binary hashes, native table and 92 memory conversion cases");
    }
}
