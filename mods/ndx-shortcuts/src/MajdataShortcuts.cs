using System;
using RythmFun.Ndx;
namespace RythmFun.Ndx {
    public static class MajdataShortcuts {
        static readonly ShortcutPolicy policy=new ShortcutPolicy();
        static readonly GameTracker game=new GameTracker();
        static int mask, lastMask=-1;
        static bool ready, disabled;
        public static void GameFrame(object instance) { game.Observe(instance); }
        // Called on the main thread before native auxiliary button events are dispatched.
        public static int FilterButton(int state,int zone) {
            if(disabled)return state;
            int bit=zone==9?1:zone==11?2:zone==8?4:0;
            if(bit==0)return state; // Eight circle buttons and Service stay unchanged.
            if(state==1)mask|=bit; else mask&=~bit;
            return zone==9 && Playing(game.Current) ? 0 : state;
        }
        static bool Playing(object current) {
            return current!=null && Runtime.Read(current.GetType(),current,"State").ToString()=="Running"
                && Convert.ToDouble(Runtime.Read(current.GetType(),current,"ThisFrameSec"))>=0;
        }
        public static void InputFrame() {
            if(disabled)return;
            try {
                if(!ready){ready=true;Runtime.Log("READY Majdata: physical down/P1=skip on release during Running; three auxiliaries=quit; third button keeps native function");}
                if(mask!=lastMask){Runtime.Log("AUX "+mask);lastMask=mask;}
                object current=game.Current;
                bool playing=Playing(current);
                var action=policy.Update(mask,playing,Runtime.Focused,GameTracker.Session(current));
                if(action==Shortcut.Quit)Runtime.Quit();
                if(action==Shortcut.Skip) {
                    bool practice=(bool)Runtime.Read(current.GetType(),current,"IsPracticeMode");
                    var skip=current.GetType().GetMethod("TrackSkipTo",Runtime.Flags);
                    if(skip==null)throw new MissingMethodException("TrackSkipTo");
                    skip.Invoke(current,new object[]{practice?"Practice":"List",0});
                    Runtime.Log("SKIP native TrackSkipTo during Running");
                }
            }catch(Exception e){disabled=true;Runtime.Log("DISABLED "+e);}
        }
    }
}
