using System;
using System.Collections;
using System.Collections.Generic;
using System.Reflection;
using HarmonyLib;
using MelonLoader;
using TMPro;
using UnityEngine;
using RythmFun.Timing;

[assembly: MelonInfo(typeof(MagicalTimingSteps),"RythmFun Magical Timing Steps","1.0.0","Local mod")]
[assembly: MelonGame("sega-interactive","Sinmai")]

public sealed class MagicalTimingSteps : MelonMod {
 sealed class Snapshot {
  public TextMeshProUGUI Label;
  public string Text;
  public bool Rich,Auto;
  public float Min,Max,Size;
  public void Restore() {
   if(Label==null)return;
   Label.text=Text;Label.richText=Rich;Label.enableAutoSizing=Auto;
   Label.fontSizeMin=Min;Label.fontSizeMax=Max;Label.fontSize=Size;
  }
 }
 static MagicalTimingSteps self;
 HarmonyLib.Harmony patches;
 FieldInfo controllersField,entriesField;
 bool ready,pending;
 int waitFrames;
 readonly List<Snapshot> originals=new List<Snapshot>();
 readonly HashSet<int> decorated=new HashSet<int>();
 static readonly string[] Rows={"_tap","_hold","_slide","_touch","_break"};

 public override void OnLateInitializeMelon() {
  self=this;
  try {
   System.Type aqua=null;
   foreach(var assembly in AppDomain.CurrentDomain.GetAssemblies()) {
    aqua=assembly.GetType("AquaMai.Mods.UX.JudgeAccuracyInfo",false);if(aqua!=null)break;
   }
   if(aqua==null)throw new MissingMemberException("AquaMai JudgeAccuracyInfo is required");
   controllersField=AccessTools.Field(aqua,"Controllers");entriesField=AccessTools.Field(aqua,"EntryList");
   if(controllersField==null||entriesField==null)throw new MissingFieldException("AquaMai accuracy layout changed");
   // Resolve all native table fields before patching. Original columns remain intact.
   foreach(var name in Rows)if(AccessTools.Field(typeof(Monitor.Result.ScoreBoardController),name)==null)throw new MissingFieldException(name);
   if(AccessTools.Field(typeof(Monitor.Result.ScoreBoardRowObject),"_perfect")==null ||
      AccessTools.Field(typeof(Monitor.Result.ScoreBoardColumnObject),"_numberText")==null)throw new MissingFieldException("Native AVG cell");
   patches=new HarmonyLib.Harmony("local.rythmfun.magical-timing-steps");
   patches.Patch(AccessTools.DeclaredMethod(typeof(Process.ResultProcess),"OnStart"),postfix:new HarmonyMethod(typeof(MagicalTimingSteps),"ResultStarted"));
   patches.Patch(AccessTools.DeclaredMethod(typeof(Process.ResultProcess),"OnRelease"),prefix:new HarmonyMethod(typeof(MagicalTimingSteps),"ResultReleased"));
   ready=true;
   MelonLogger.Msg("Magical Timing Steps ready: native AVG retained with equivalent steps of 0.1; RAW and S.D. untouched; no timing changes.");
  }catch(Exception e){if(patches!=null)patches.UnpatchSelf();MelonLogger.Error("Timing Steps disabled: "+e);}
 }
 public static void ResultStarted(){if(self!=null&&self.ready){self.Restore();self.pending=true;self.waitFrames=0;}}
 public static void ResultReleased(){if(self!=null){self.pending=false;self.Restore();}}
 static object Field(object target,string name){return AccessTools.Field(target.GetType(),name).GetValue(target);}
 static TextMeshProUGUI Cell(object controller,string row){return (TextMeshProUGUI)Field(Field(Field(controller,row),"_perfect"),"_numberText");}
 void Decorate(TextMeshProUGUI label,string value) {
  if(label==null)throw new MissingMemberException("Native AVG text is missing");
  originals.Add(new Snapshot {Label=label,Text=label.text,Rich=label.richText,Auto=label.enableAutoSizing,
   Min=label.fontSizeMin,Max=label.fontSizeMax,Size=label.fontSize});
  label.richText=true;
  label.fontSizeMax=label.fontSize;
  label.fontSizeMin=label.fontSize*0.65f;
  label.enableAutoSizing=true;
  label.text=value;
 }
 public override void OnUpdate() {
  if(!ready||!pending)return;
  try {
   var controllers=(Array)controllersField.GetValue(null);var entries=(Array)entriesField.GetValue(null);
   if(controllers==null||entries==null)return;
   for(int player=0;player<controllers.Length;player++) {
    var controller=controllers.GetValue(player) as Component;
    var entry=entries.GetValue(player);
    if(controller==null || entry==null || decorated.Contains(controller.GetInstanceID()))continue;
    var lists=(Array)Field(entry,"DiffList");
    var header=Cell(controller,Rows[0]);
    Decorate(header,header.text+"\n<size=45%>PASOS DE 0.1</size>");
    for(int row=0;row<4;row++) {
     var hits=(IList)lists.GetValue(row);var label=Cell(controller,Rows[row+1]);
     if(hits==null||hits.Count==0)continue;
     double total=0;foreach(var hit in hits)total+=Convert.ToDouble(hit);
     // Use the actual full-precision mean in milliseconds, never the rounded AVG label.
     var conversion=StepConversion.FromMilliseconds(total/hits.Count);
     Decorate(label,label.text+"\n<size=45%>"+conversion.Text+"</size>");
    }
    decorated.Add(controller.GetInstanceID());
    MelonLogger.Msg("Added 0.1-step equivalents to accuracy AVG for player "+player+"; native timing preserved.");
   }
   // Both controllers are ready before the first post-start frame in normal play.
   // Waiting also tolerates AquaMai postfix ordering and late controller construction.
   if(++waitFrames>=120)pending=false;
  }catch(Exception e){Restore();pending=false;ready=false;MelonLogger.Error("Timing Steps restored native table: "+e);}
 }
 void Restore(){foreach(var value in originals)try{value.Restore();}catch{} originals.Clear();decorated.Clear();}
 public override void OnDeinitializeMelon(){Restore();ready=false;if(patches!=null)patches.UnpatchSelf();self=null;}
}
