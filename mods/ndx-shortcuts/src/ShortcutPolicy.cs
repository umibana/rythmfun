namespace RythmFun.Ndx {
    public enum Shortcut { None, Skip, Quit }
    public sealed class ShortcutPolicy {
        bool armed, candidate;
        int previous, previousSession;
        public Shortcut Update(int buttons, bool playing, bool focused, int session) {
            buttons &= 7;
            if(session != previousSession) { candidate=false; previousSession=session; }
            if(!focused) { armed=false; candidate=false; previous=buttons; return Shortcut.None; }
            if(!playing) candidate=false;
            if(buttons==0) {
                bool skip=candidate && playing;
                armed=true; candidate=false; previous=0;
                return skip ? Shortcut.Skip : Shortcut.None;
            }
            if(buttons==7 && armed) {
                armed=false; candidate=false; previous=buttons; return Shortcut.Quit;
            }
            if(buttons!=1) candidate=false;
            else if(previous==0 && armed && playing) candidate=true;
            previous=buttons;
            return Shortcut.None;
        }
    }
}
namespace RythmFun.Ndx {
    public sealed class SdezQuitPolicy {
        bool armed;
        public Shortcut Update(int buttons, bool focused) {
            buttons &= 7;
            if(!focused) { armed=false; return Shortcut.None; }
            if(buttons==0)armed=true;
            if(buttons==3 && armed) { armed=false; return Shortcut.Quit; }
            return Shortcut.None;
        }
    }
}
