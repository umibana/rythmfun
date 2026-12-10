using System;
using System.Linq;
using Mono.Cecil;
class ApiTests {
 static void Check(bool condition,string message){if(!condition)throw new Exception(message);}
 static void Main(string[] args){
  using(var game=AssemblyDefinition.ReadAssembly(args[0])) {
   var board=game.MainModule.GetType("Monitor.Result.ScoreBoardController");
   foreach(var field in new[]{"_tap","_hold","_slide","_touch","_break"})Check(board.Fields.Any(f=>f.Name==field),"Native row missing: "+field);
   var row=game.MainModule.GetType("Monitor.Result.ScoreBoardRowObject");Check(row.Fields.Any(f=>f.Name=="_perfect"),"Native AVG column missing");
   var column=game.MainModule.GetType("Monitor.Result.ScoreBoardColumnObject");Check(column.Fields.Any(f=>f.Name=="_numberText" && f.FieldType.FullName=="TMPro.TextMeshProUGUI"),"Native TMP text missing");
   var result=game.MainModule.GetType("Process.ResultProcess");Check(result.Methods.Any(m=>m.Name=="OnStart")&&result.Methods.Any(m=>m.Name=="OnRelease"),"Result lifecycle changed");
  }
  using(var mod=AssemblyDefinition.ReadAssembly(args[1])) {
   bool fullAverage=false;
   foreach(var t in mod.MainModule.Types)foreach(var m in t.Methods.Where(m=>m.HasBody))foreach(var i in m.Body.Instructions) {
    var call=i.Operand as MethodReference;if(call==null)continue;
    if(call.FullName.Contains("StepConversion::FromMilliseconds"))fullAverage=true;
    Check(!call.DeclaringType.FullName.StartsWith("Manager.InputManager"),"Input modifications forbidden");
    Check(!call.DeclaringType.FullName.StartsWith("Manager.Sound"),"Audio modifications forbidden");
    Check(!call.DeclaringType.FullName.StartsWith("Manager.GamePlayManager"),"Score modifications forbidden");
    Check(!call.Name.StartsWith("set_AdjustTiming")&&!call.Name.StartsWith("set_JudgeTiming"),"Timing writes forbidden");
   }
   Check(fullAverage,"Converter must consume full precision averages, not display text");
  }
  Console.WriteLine("PASS native table API and display-only boundaries");
 }
}
