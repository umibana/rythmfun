using System;
using RythmFun.Ndx;
class SdezQuitTests {
    static int checks;
    static void Expect(SdezQuitPolicy p,int buttons,bool focused,Shortcut expected) {
        checks++;
        if(p.Update(buttons,focused)!=expected)throw new Exception("Unexpected action for mask "+buttons);
    }
    static void Main() {
        var p=new SdezQuitPolicy();
        Expect(p,3,true,Shortcut.None);
        Expect(p,0,true,Shortcut.None);
        Expect(p,1,true,Shortcut.None);
        Expect(p,0,true,Shortcut.None);
        Expect(p,2,true,Shortcut.None);
        Expect(p,3,true,Shortcut.Quit);
        Expect(p,3,true,Shortcut.None);
        Expect(p,1,true,Shortcut.None);
        Expect(p,3,true,Shortcut.None);
        Expect(p,0,true,Shortcut.None);
        Expect(p,7,true,Shortcut.None);
        Expect(p,0,true,Shortcut.None);
        Expect(p,3,false,Shortcut.None);
        Expect(p,3,true,Shortcut.None);
        Expect(p,0,true,Shortcut.None);
        Expect(p,3,true,Shortcut.Quit);
        Console.WriteLine(checks+" SDEZ quit checks passed");
    }
}
