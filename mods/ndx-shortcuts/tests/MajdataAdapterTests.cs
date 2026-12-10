using System;
using RythmFun.Ndx;
namespace UnityEngine {
    public static class Application {
        public static bool isFocused { get {return true;} }
        public static int Quits;
        public static void Quit(int exitCode) { Quits++; }
    }
}
class SongFixture {
    public string State="Running";
    public double ThisFrameSec=10;
    public bool IsPracticeMode=false;
    public int Skips;
    public string Target;
    private void TrackSkipTo(string scene,int delay) {Skips++;Target=scene;State="Ended";}
}
class MajdataAdapterTests {
    sealed class WindowFixture : IWindowCloseApi {
        public uint CurrentProcess {get{return 100;}}
        public IntPtr Foreground {get{return new IntPtr(42);}}
        public uint WindowOwner=100;
        public int Posts;
        public uint Owner(IntPtr window){return WindowOwner;}
        public bool PostClose(IntPtr window){Posts++;return true;}
    }
    static void Require(bool value,string message) {if(!value)throw new Exception(message);}
    static void Feed(int mask) {
        MajdataShortcuts.FilterButton((mask&1)!=0?1:0,9);
        Require(MajdataShortcuts.FilterButton((mask&2)!=0?1:0,11)==((mask&2)!=0?1:0),"up keeps native function");
        Require(MajdataShortcuts.FilterButton((mask&4)!=0?1:0,8)==((mask&4)!=0?1:0),"third keeps native function");
        MajdataShortcuts.InputFrame();
    }
    static void Main() {
        var window=new WindowFixture();WindowClose.Request(window);
        Require(window.Posts==1,"stripped Unity can close its own window");
        window.WindowOwner=200;
        try{WindowClose.Request(window);throw new Exception("must reject another process");}catch(InvalidOperationException){}
        Require(window.Posts==1,"never close another app");
        for(int i=0;i<8;i++)Require(MajdataShortcuts.FilterButton(1,i)==1,"ring untouched");
        Require(MajdataShortcuts.FilterButton(1,10)==1,"unrelated service untouched");
        var song=new SongFixture();MajdataShortcuts.GameFrame(song);
        Feed(0);Feed(1);Require(song.Skips==0,"no skip on press");Feed(0);
        Require(song.Skips==1 && song.Target=="List","native skip on release");
        song=new SongFixture();MajdataShortcuts.GameFrame(song);Feed(0);
        Feed(1);Feed(3);Feed(7);
        Require(song.Skips==0 && UnityEngine.Application.Quits==1,"quit chord without native skip");
        Feed(7);Feed(0);Require(UnityEngine.Application.Quits==1,"held quit only once");
        song.State="Loading";Feed(1);Feed(0);Require(song.Skips==0,"ignore loading");
        song.State="Running";song.ThisFrameSec=-3;Feed(1);Feed(0);Require(song.Skips==0,"ignore countdown");
        song.ThisFrameSec=10;song.IsPracticeMode=true;Feed(1);Feed(0);
        Require(song.Skips==1 && song.Target=="Practice","practice uses native return target");
        Console.WriteLine("Majdata adapter integration checks passed");
    }
}
