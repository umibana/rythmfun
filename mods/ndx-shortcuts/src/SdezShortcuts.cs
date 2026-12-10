using System;
using System.Reflection;
using HarmonyLib;
using MelonLoader;
using RythmFun.Ndx;
[assembly: MelonInfo(typeof(SdezNdxShortcuts),"RythmFun NDX Shortcuts","1.1.0","Local mod")]
[assembly: MelonGame("sega-interactive","Sinmai")]
public sealed class SdezNdxShortcuts : MelonMod {
    static readonly SdezQuitPolicy policy=new SdezQuitPolicy();
    static Type mecha;
    static MethodInfo getRaw;
    static object down, up, select;
    static bool disabled;
    static int lastMask=-1;
    public override void OnInitializeMelon() {
        try {
            mecha=Runtime.Find("IO.MechaManager");
            var jvs=Runtime.Find("IO.Jvs"); var button=Runtime.Find("DB.JvsButtonID");
            down=Enum.Parse(button,"Select_1P"); up=Enum.Parse(button,"Service"); select=Enum.Parse(button,"Test");
            getRaw=jvs.GetMethod("GetRawState",new[]{button});
            if(getRaw==null)throw new Exception("Unsupported game API");
            var harmony=new HarmonyLib.Harmony("local.RythmFun.NdxShortcuts");
            harmony.Patch(Runtime.Find("Manager.InputManager").GetMethod("UpdateAmInput"),postfix:new HarmonyMethod(typeof(SdezNdxShortcuts).GetMethod("InputFrame")));
            Runtime.Log("READY SDEZ: up + down=quit; native inputs and song skip unchanged");
            MelonLogger.Msg("NDX shortcuts ready: up + down to close.");
        }catch(Exception e){disabled=true; MelonLogger.Error("NDX shortcuts disabled: "+e);Runtime.Log("DISABLED "+e);}
    }
    static bool Pressed(object jvs,object button) { return (bool)getRaw.Invoke(jvs,new[]{button}); }
    public static void InputFrame() {
        if(disabled)return;
        try {
            if(!(bool)Runtime.Read(mecha,null,"IsInitialized"))return;
            object jvs=Runtime.Read(mecha,null,"Jvs");
            int mask=(Pressed(jvs,down)?1:0)|(Pressed(jvs,up)?2:0)|(Pressed(jvs,select)?4:0);
            if(mask!=lastMask){Runtime.Log("AUX "+mask);lastMask=mask;}
            if(policy.Update(mask,Runtime.Focused)==Shortcut.Quit)Runtime.Quit();
        }catch(Exception e){disabled=true;Runtime.Log("DISABLED "+e);MelonLogger.Error("NDX shortcuts disabled: "+e.Message);}
    }
}
