using System;
using System.Linq;
using System.IO;
using Mono.Cecil;
using Mono.Cecil.Cil;
class GameApiTests {
 static int checks;
 static void Check(bool b,string why){checks++;if(!b)throw new Exception(why);}
 static MethodDefinition M(AssemblyDefinition a,string t,string m){return a.MainModule.GetType(t).Methods.Single(x=>x.Name==m);}
 static bool Calls(MethodDefinition m,string name){return m.Body.Instructions.Any(i=>i.Operand is MethodReference && ((MethodReference)i.Operand).FullName.Contains(name));}
 static void Constant(MethodDefinition m,float value){Check(m.Body.Instructions.Any(i=>i.OpCode.Code==Code.Ldc_R4 && Math.Abs((float)i.Operand-value)<0.0001),"Native constant changed: "+m.FullName+" / "+value);}
 static void Main(string[] a){
  using(var game=AssemblyDefinition.ReadAssembly(a[0])) {
   var update=M(game,"Process.GameProcess","OnUpdate");
   Check(Calls(update,"NotesManager::StartPlay") && Calls(update,"SoundManager::StartMusic"),"Native clock/music launch changed");
   Check(update.Body.Instructions.Any(i=>i.OpCode.Code==Code.Ldc_I4_S && Convert.ToInt32(i.Operand)==91),"Native 91ms launch wait changed");
   Check(Calls(M(game,"Process.GameProcess","UpdateNotes"),"NotesManager::UpdateTimer"),"Gameplay clock update changed");
   Check(Calls(M(game,"Manager.NotesManager","StartPlay"),"Stopwatch::StartNew"),"Native clock no longer stopwatch");
   Check(Calls(M(game,"Manager.SoundManager","MusicPrepareForFileName"),"SoundCtrl::LoadCueSheet"),"Native music loading changed");
   Check(Calls(M(game,"Manager.SoundManager","StartMusic"),"SoundManager::Pause"),"Native prepared start changed");
   var aoffset=M(game,"Manager.UserDatas.UserOption","GetAdjustMSec");
   Constant(aoffset,10); Constant(aoffset,16.666666f);
   Check(aoffset.Body.Instructions.Any(i=>i.OpCode.Code==Code.Ldc_I4_S && Convert.ToInt32(i.Operand)==36),"Native default A bias changed");
   Constant(M(game,"Manager.UserDatas.UserOption","GetJudgeTimingFrame"),10);
   var judge=M(game,"NoteJudge","GetJudgeTiming"); Constant(judge,16.666666f);
   Check(judge.Body.Instructions.Take(8).Any(i=>i.OpCode.Code==Code.Sub),"Native B sign changed");
   Check(Calls(M(game,"Monitor.NoteBase","NoteCheck"),"InputManager::InGameButtonDown"),"Tap no longer uses gameplay input buffer");
   Check(Calls(M(game,"Monitor.NoteBase","Judge"),"NoteJudge::GetJudgeTiming"),"Tap judge path changed");
   var input=M(game,"Manager.InputManager","InGameButtonDown");
   Check(input.Body.Instructions.Any(i=>i.Operand is FieldReference && ((FieldReference)i.Operand).Name=="GameButtonDown"),"Buffered gameplay input changed");
  }
  Check(File.Exists(a[1]),"Calibration adapter not built yet");
  using(var mod=AssemblyDefinition.ReadAssembly(a[1])) {
   Check(mod.MainModule.GetType("MagicalCalibration").Methods.Any(m=>m.Name=="SelectionInterrupted"),"Native transitions must cancel calibration");
   var methods=mod.MainModule.Types.SelectMany(t=>t.Methods).Where(m=>m.HasBody).ToArray();
   foreach(var target in new[]{"SoundManager::MusicPrepareForFileName","SoundManager::StartMusic","NotesManager::StartPlay","NotesManager::UpdateTimer","NotesManager::GetCurrentMsec","InputManager::InGameButtonDown","NoteJudge::GetJudgeTiming","UserOption::GetAdjustMSec","UserOption::GetJudgeTimingFrame"})
    Check(methods.Any(m=>Calls(m,target)),"Adapter missing native path "+target);
   foreach(var m in methods) foreach(var i in m.Body.Instructions) {
    var call=i.Operand as MethodReference;if(call==null)continue;
    Check(call.DeclaringType.FullName!="UnityEngine.AudioSource" && call.DeclaringType.FullName!="UnityEngine.AudioSettings","Separate Unity audio forbidden");
    Check(!call.Name.StartsWith("set_AdjustTiming") && !call.Name.StartsWith("set_JudgeTiming"),"Offset mutation forbidden");
    Check(!(call.DeclaringType.FullName=="Manager.GamePlayManager"),"Score/gameplay manager mutations forbidden");
   }
  }
  Console.WriteLine("PASS native timing and adapter contracts ("+checks+" checks)");
 }
}
