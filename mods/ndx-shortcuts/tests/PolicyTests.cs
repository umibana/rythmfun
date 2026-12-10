using System;
using System.Collections.Generic;
using RythmFun.Ndx;
class PolicyTests {
    static int checks;
    static void Expect(Shortcut actual, Shortcut expected, string message) {
        checks++; if(actual != expected) throw new Exception(message+": "+actual+" != "+expected);
    }
    static Shortcut Send(ShortcutPolicy p, int buttons, bool playing=true, bool focused=true, int session=1) {
        return p.Update(buttons,playing,focused,session);
    }
    static void Main() {
        var anyDown=new[]{true,true}; var anyPush=new[]{true,true};
        var down=new[]{new List<int>{8},new List<int>{8}}; var push=new[]{new List<int>{3,8},new List<int>{8}};
        var hold=new long[2,9];var repeat=new long[2,9];hold[0,8]=1000;hold[1,8]=1000;hold[0,3]=900;
        SdezInputReservation.ClearSelect(anyDown,anyPush,down,push,hold,repeat);
        if(anyDown[0] || down[0].Count!=0 || !anyPush[0] || push[0].Count!=1 || push[0][0]!=3)
            throw new Exception("Select must leave no aggregate event while ring input survives");
        if(hold[0,8]!=0 || repeat[0,8]!=4294967295L || hold[0,3]!=900 || !anyDown[1] || hold[1,8]!=1000)
            throw new Exception("Select hold/repeat must be neutral; other player and ring stay intact");
        var p=new ShortcutPolicy();
        Expect(Send(p,7),Shortcut.None,"startup held chord ignored");
        Send(p,0); Expect(Send(p,1),Shortcut.None,"top press waits for release");
        Expect(Send(p,1),Shortcut.None,"holding top does not repeat");
        Expect(Send(p,0),Shortcut.Skip,"top release skips");
        Expect(Send(p,0),Shortcut.None,"skip only once");
        Send(p,1); Send(p,3); Expect(Send(p,7),Shortcut.Quit,"three buttons close");
        Expect(Send(p,7),Shortcut.None,"held chord closes once");
        Expect(Send(p,1),Shortcut.None,"partial release cannot skip");
        Expect(Send(p,0),Shortcut.None,"quit never also skips");
        Send(p,1); Send(p,5); Expect(Send(p,0),Shortcut.None,"any second button cancels skip");
        Send(p,2); Send(p,3); Send(p,1); Expect(Send(p,0),Shortcut.None,"mixed gesture never becomes tap");
        Send(p,1,false); Expect(Send(p,0,true),Shortcut.None,"press outside song cannot carry into song");
        Send(p,1,true); Send(p,1,false); Expect(Send(p,0,true),Shortcut.None,"leaving play cancels pending tap");
        Send(p,1); Expect(Send(p,0,true,false),Shortcut.None,"focus loss cancels tap");
        Expect(Send(p,7,true,true),Shortcut.None,"focus regain requires neutral");
        Send(p,0); Send(p,1); Expect(Send(p,0,true,true,2),Shortcut.None,"song change cancels tap");
        Send(p,0,false); Expect(Send(p,7,false),Shortcut.Quit,"close also works in menus");
        Console.WriteLine(checks+" shortcut policy checks passed");
    }
}
