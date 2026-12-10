using System;
using System.Linq;
using Mono.Cecil;
class SdezApiTests {
    static void Require(bool condition,string name) {if(!condition)throw new Exception("Unsupported SDEZ API: "+name);}
    static void Main(string[] args) {
        using(var game=AssemblyDefinition.ReadAssembly(args[0])) {
            var types=game.MainModule.Types;
            var mecha=types.Single(t=>t.FullName=="IO.MechaManager");
            Require(mecha.Properties.Any(p=>p.Name=="Jvs") || mecha.Fields.Any(f=>f.Name=="Jvs"),"Jvs");
            Require(mecha.Properties.Any(p=>p.Name=="IsInitialized") || mecha.Fields.Any(f=>f.Name=="IsInitialized"),"IsInitialized");
            var input=types.Single(t=>t.FullName=="Manager.InputManager");
            foreach(var name in new[]{"SystemButtonPush","SystemButtonDown","PlayerButtonPush","PlayerButtonDown","GameButtonPush","GameButtonDown","AnyButtonDown","AnyButtonPush","DownButtonList","PushButtonList","PlayerButtonPushTime","PlayerButtonRepeatTime"})
                Require(input.Fields.Any(f=>f.Name==name),name);
            Require(input.Methods.Any(m=>m.Name=="UpdateAmInput" && m.Parameters.Count==0),"UpdateAmInput");
            Require(types.Single(t=>t.FullName=="IO.Jvs").Methods.Any(m=>m.Name=="GetRawState" && m.Parameters.Count==1),"GetRawState");
            var process=types.Single(t=>t.FullName=="Process.GameProcess");
            foreach(var name in new[]{"_sequence","_startMusic","_isPauseGame"})Require(process.Fields.Any(f=>f.Name==name),name);
            Require(process.Methods.Any(m=>m.Name=="OnUpdate" && m.Parameters.Count==0),"GameProcess.OnUpdate");
            Require(types.Single(t=>t.FullName=="Manager.GamePlayManager").Methods.Any(m=>m.Name=="SetTrackSkipFlag" && m.Parameters.Count==2),"SetTrackSkipFlag");
            Require(types.Single(t=>t.FullName=="Manager.UserDataManager").Methods.Any(m=>m.Name=="GetUserData" && m.Parameters.Count==1 && m.Parameters[0].ParameterType.FullName=="System.Int64"),"GetUserData(Int64)");
        }
        Console.WriteLine("SDEZ installed API checks passed");
    }
}
