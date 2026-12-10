using System;
using System.Collections;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Reflection;
using System.Security.Cryptography;
using HarmonyLib;
using MelonLoader;
using UnityEngine;
using Manager;
using MAI2.Util;
using RythmFun.MagicalCalibration;

[assembly: MelonInfo(typeof(MagicalCalibration), "RythmFun Magical Calibration", "1.0.2", "Local mod")]
[assembly: MelonGame("sega-interactive", "Sinmai")]

public sealed class MagicalCalibration : MelonMod {
 enum Phase { Idle, Arming, Preparing, Starting, Running, Results, Cancelled }
 static MagicalCalibration self;
 HarmonyLib.Harmony patches;
 bool ready, visible, timerOwned, musicOwned, restorePending;
 Process.MusicSelectProcess selection;
 Phase phase;
 CalibrationSession session;
 Stopwatch prepareWait, startWait;
 int button=3, previewId=-1, savedPreview=-1, neutralFrames, drainFrames;
 readonly List<SoundManager.PlayerID> pausedBgm=new List<SoundManager.PlayerID>();
 float adjustMs, judgeFrames;
 double currentA, currentB, nowMs;
 string status="", audioPath;
 GUIStyle title, text, row, action;

 public override void OnLateInitializeMelon() {
  self=this;
  try {
#pragma warning disable 618
   string root=MelonUtils.GameDirectory;
#pragma warning restore 618
   VerifyHash(Path.Combine(root,"Sinmai_Data","Managed","Assembly-CSharp.dll"), GameContract.GameHash);
   audioPath=Path.Combine(root,"UserData","RythmFun.MagicalCalibration","beat");
   VerifyHash(audioPath+".acb",GameContract.AcbHash); VerifyHash(audioPath+".awb",GameContract.AwbHash);
   Require(typeof(Process.MusicSelectProcess),"OnUpdate");
   Require(typeof(Process.MusicSelectProcess),"OnRelease");
   patches=new HarmonyLib.Harmony("local.rythmfun.magical-calibration");
   patches.Patch(Require(typeof(Process.MusicSelectProcess),"OnUpdate"), prefix:new HarmonyMethod(typeof(MagicalCalibration),"SelectUpdate"));
   patches.Patch(Require(typeof(Process.MusicSelectProcess),"OnRelease"), prefix:new HarmonyMethod(typeof(MagicalCalibration),"SelectRelease"));
   patches.Patch(Require(typeof(SoundManager),"PreviewPlay"),prefix:new HarmonyMethod(typeof(MagicalCalibration),"PreviewRequested"));
   patches.Patch(Require(typeof(ProcessManager),"OnGotoTestMode"),prefix:new HarmonyMethod(typeof(MagicalCalibration),"SelectionInterrupted"));
   patches.Patch(Require(typeof(ProcessManager),"OnGotoErrorMode"),prefix:new HarmonyMethod(typeof(MagicalCalibration),"SelectionInterrupted"));
   patches.Patch(Require(typeof(Process.GameProcess),"OnStart"),prefix:new HarmonyMethod(typeof(MagicalCalibration),"SelectionInterrupted"));
   ready=true;
   MelonLogger.Msg("Magical Calibration ready: F9 in music selection. Native CRI music, NotesManager, InGameButtonDown and A/B judgment; ten beats; Enter/ring4 starts, arrows/ring8+1 choose, Backspace/ring5 back.");
  } catch(Exception e) {
   if(patches!=null)patches.UnpatchSelf(); ready=false;
   MelonLogger.Error("Magical Calibration disabled: "+e);
  }
 }
 static MethodInfo Require(System.Type t,string name) {
  var m=AccessTools.DeclaredMethod(t,name);if(m==null)throw new MissingMethodException(t.FullName,name);return m;
 }
 static void VerifyHash(string path,string expected) {
  using(var stream=File.OpenRead(path))using(var sha=SHA256.Create()) {
   string actual=BitConverter.ToString(sha.ComputeHash(stream)).Replace("-","");
   if(actual!=expected)throw new InvalidDataException("Timing/audio contract mismatch: "+Path.GetFileName(path));
  }
 }
 public static bool PreviewRequested(int __0) {
  if(self==null||!self.ready)return true;
  if(self.visible)return false;
  self.previewId=__0;return true;
 }
 public static void SelectionInterrupted() {
  if(self!=null && self.visible)self.Close(false);
 }
 public static void SelectRelease(Process.MusicSelectProcess __instance) {
  if(self==null || self.selection!=__instance)return;
  self.Close(false); self.selection=null; self.drainFrames=0;
 }
 public static bool SelectUpdate(Process.MusicSelectProcess __instance) {
  if(self==null||!self.ready)return true;
  try{return self.TickSelection(__instance);}
  catch(Exception e){self.Fail(e);return !self.visible;}
 }
 bool TickSelection(Process.MusicSelectProcess current) {
  if(selection!=current) { if(visible)Close(false); selection=current; }
  if(!visible && !restorePending && drainFrames==0 && !Input.GetKeyDown(KeyCode.F9))return true;
  int mainSequence=Convert.ToInt32(AccessTools.Field(typeof(Process.MusicSelectProcess),"_mainSequence").GetValue(current));
  if(visible && mainSequence!=3) {Close(false);return true;}
  if(Input.GetKeyDown(KeyCode.F9)) {
   if(visible)Close(true);
   else {
    var subSequences=(Array)AccessTools.Field(typeof(Process.MusicSelectProcess),"_currentPlayerSubSequence").GetValue(current);
    int subSequence=Convert.ToInt32(subSequences.GetValue(0));
    bool secondPlayer=Singleton<UserDataManager>.Instance.GetUserData(1).IsEntry;
    MelonLogger.Msg("F9 request: stage="+mainSequence+" page="+subSequence+" focused="+Application.isFocused+" secondPlayer="+secondPlayer);
    if(SelectionAccess.CanOpen(mainSequence,subSequence,Application.isFocused,secondPlayer))Open();
    else MelonLogger.Warning("F9 calibration requires stable 1P selection, foreground focus and no second player; see request state above.");
   }
  }
  if(!visible) {
   if(restorePending && drainFrames>=2) {restorePending=false;if(savedPreview>=0)SoundManager.PreviewPlay(savedPreview);}
   if(drainFrames>0) {
    if(AllReleased())drainFrames--;else drainFrames=2;
    return false;
   }
   return true;
  }
  if(!Application.isFocused) {
   Cancel("Prueba cancelada al perder el foco. Repite para medir.");return false;
  }
  bool busy=phase==Phase.Arming||phase==Phase.Preparing||phase==Phase.Starting||phase==Phase.Running;
  int ringDown=0;
  for(int i=0;i<8;i++)if(InputManager.InGameButtonDown(0,(InputManager.ButtonSetting)i))ringDown|=1<<i;
  var command=PanelControls.Resolve(busy,button,ringDown,
   Input.GetKeyDown(KeyCode.LeftArrow),Input.GetKeyDown(KeyCode.RightArrow),
   Input.GetKeyDown(KeyCode.Return)||Input.GetKeyDown(KeyCode.KeypadEnter),Input.GetKeyDown(KeyCode.Backspace));
  if(command==PanelCommand.Close){Close(true);return false;}
  if(command==PanelCommand.Cancel){Cancel("Prueba cancelada. Enter / aro 4 para repetir.");return false;}
  if(command==PanelCommand.Previous)button=(button+7)%8;
  if(command==PanelCommand.Next)button=(button+1)%8;
  if(command==PanelCommand.Start)Begin();
  if(phase==Phase.Arming) {
   if(AllReleased())neutralFrames++;else neutralFrames=0;
   if(neutralFrames>=2)Prepare();
  } else if(phase==Phase.Preparing) {
   if(SoundManager.IsMusicPrepare()) {
    NotesManager.StartPlay(0f);timerOwned=true;
    startWait=Stopwatch.StartNew();phase=Phase.Starting;
   } else if(prepareWait.ElapsedMilliseconds>5000)Cancel("No se pudo preparar el audio nativo. Repite la prueba.");
  } else if(phase==Phase.Starting || phase==Phase.Running) {
   // This is the process-update stage where GameProcess.UpdateNotes samples its clock.
   NotesManager.UpdateTimer(); nowMs=NotesManager.GetCurrentMsec();
   if(phase==Phase.Starting && startWait.ElapsedMilliseconds>TimingContract.MusicStartWaitMs) {
    SoundManager.StartMusic();phase=Phase.Running;
    MelonLogger.Msg("Calibration music start at native note clock "+nowMs.ToString("F3",CultureInfo.InvariantCulture)+"ms; A="+currentA+" B="+currentB);
   } else if(phase==Phase.Running) {
    double effective=nowMs-adjustMs-judgeFrames*TimingContract.FrameMs;
    if(InputManager.InGameButtonDown(0,(InputManager.ButtonSetting)button)) {
     int beat=session.FindBeat(effective);
     if(beat>=0) {
      float difference=(float)(nowMs-(TimingContract.FirstMeasuredMs+beat*TimingContract.IntervalMs+adjustMs));
      // Exactly the Tap judge correction, including any active Harmony adjustment.
      NoteJudge.GetJudgeTiming(ref difference,judgeFrames,NoteJudge.EJudgeType.Tap);
      session.Record(beat,difference);
     }
    }
    if(session.Complete(effective)) {
     phase=Phase.Results;StopOwned();
     status=session.Count==10?"Prueba completa.":"Prueba incompleta: los omitidos no cuentan como cero.";
     MelonLogger.Msg("Calibration result: "+session.Count+"/10, mean="+(session.Average.HasValue?session.Average.Value.ToString("F3",CultureInfo.InvariantCulture):"none")+"ms; no offsets changed.");
    } else if(SoundManager.IsEndMusic() && nowMs>1000)Cancel("El audio terminó antes de completar la prueba. Resultado invalidado.");
   }
  }
  return false; // Menu logic never receives the calibration button presses.
 }
 static bool ClockPlaying() { return (bool)AccessTools.Field(typeof(NotesManager),"_isPlaying").GetValue(null); }
 bool AllReleased() {
  for(int i=0;i<8;i++)if(InputManager.InGameButtonPush(0,(InputManager.ButtonSetting)i))return false;
  return !InputManager.IsButtonPush(0) && !InputManager.IsTouchPanelPush(0);
 }
 void Open() {
  if(ClockPlaying()) {MelonLogger.Warning("Calibration unavailable while a native note clock is active.");return;}
  savedPreview=previewId; session=null;phase=Phase.Idle;status="";nowMs=0;
  visible=true;restorePending=false;
  try {
   SoundManager.PreviewEnd();
   var ctrl=Singleton<SoundCtrl>.Instance;
   var players=(IDictionary)AccessTools.Field(typeof(SoundCtrl),"_players").GetValue(ctrl);
   for(int p=0;p<2;p++) {
    var id=(SoundManager.PlayerID)AccessTools.Method(typeof(SoundManager),"GetPlayerID").Invoke(null,new object[]{SoundManager.PlayerID.Bgm,p});
    if(!players.Contains((int)id))continue;
    var obj=players[(int)id];
    var player=(CriAtomExPlayer)AccessTools.Field(obj.GetType(),"Player").GetValue(obj);
    if(player!=null && ctrl.IsPlaying((int)id) && !player.IsPaused()) {pausedBgm.Add(id);SoundManager.Pause(id,true);}
   }
  }catch(Exception e){Fail(e);}
 }
 void Begin() {
  if(phase==Phase.Arming || phase==Phase.Preparing || phase==Phase.Starting || phase==Phase.Running)return;
  session=new CalibrationSession();nowMs=0;neutralFrames=0;
  phase=Phase.Arming;status="Suelta los botones para comenzar.";
 }
 void Prepare() {
  var option=Singleton<UserDataManager>.Instance.GetUserData(0).Option;
  adjustMs=option.GetAdjustMSec();judgeFrames=option.GetJudgeTimingFrame();
  currentA=((int)option.AdjustTiming-20)/10.0;currentB=((int)option.JudgeTiming-20)/10.0;
  if(float.IsNaN(adjustMs)||float.IsNaN(judgeFrames)||Math.Abs(adjustMs)>1000||Math.Abs(judgeFrames)>60)
   throw new InvalidDataException("Unsupported timing adjustments");
  if(ClockPlaying())throw new InvalidOperationException("Native note clock became busy");
  musicOwned=true; // Also clean up partial native preparation on failure.
  if(!SoundManager.MusicPrepareForFileName(audioPath))throw new IOException("Missing native calibration audio");
  prepareWait=Stopwatch.StartNew();phase=Phase.Preparing;status="Preparando audio del juego...";
 }
 void StopOwned() {
  try {if(musicOwned)SoundManager.StopMusic();}
  finally {musicOwned=false;if(timerOwned){NotesManager.StopPlay();timerOwned=false;}}
 }
 void Cancel(string reason) {StopOwned();session=null;phase=Phase.Cancelled;status=reason;}
 void Close(bool resume) {
  try {StopOwned();}
  finally {
   visible=false;phase=Phase.Idle;
   foreach(var id in pausedBgm)try{SoundManager.Pause(id,false);}catch(Exception e){MelonLogger.Warning(e.Message);}
   pausedBgm.Clear();
   restorePending=resume;drainFrames=resume?2:0;
  }
 }
 void Fail(Exception e) {
  try{Cancel("Error de calibración: "+e.Message);}catch{musicOwned=false;timerOwned=false;}
  MelonLogger.Error("Calibration: "+e);
 }
 public override void OnUpdate() {
  // Cancellation must also work when a transition stops updating selection.
  if(visible && !Application.isFocused && (phase==Phase.Arming||phase==Phase.Preparing||phase==Phase.Starting||phase==Phase.Running))
   try{Cancel("Prueba cancelada al perder el foco. Repite para medir.");}catch(Exception e){Fail(e);}
 }
 public override void OnDeinitializeMelon() {
  if(visible)Close(false);ready=false;if(patches!=null)patches.UnpatchSelf();self=null;
 }
 static string Signed(double value){return value.ToString("+0.0;-0.0;0.0",CultureInfo.InvariantCulture);}
 public override void OnGUI() {
  if(!ready||!visible)return;
  // Keyboard shortcuts are handled once in the process update. Do not also
  // activate a focused IMGUI button from that same key event.
  if(Event.current.type==EventType.KeyDown || Event.current.type==EventType.KeyUp)Event.current.Use();
  if(text==null) {
   text=new GUIStyle(GUI.skin.label){fontSize=22,wordWrap=true};
   title=new GUIStyle(text){fontSize=30,fontStyle=FontStyle.Bold};
   row=new GUIStyle(text){fontSize=23,alignment=TextAnchor.MiddleLeft};
   action=new GUIStyle(GUI.skin.button){fontSize=23};
  }
  var previous=GUI.matrix;var previousColor=GUI.color;
  // 1080x1920 single-player reference, within the lower circle (center y~1380).
  float scale=Mathf.Min(Screen.width/1080f,Screen.height/1920f);
  float x=(Screen.width/scale-1080)/2, y=(Screen.height/scale-1920)/2;
  GUI.matrix=Matrix4x4.TRS(new Vector3(x*scale,y*scale,0),Quaternion.identity,new Vector3(scale,scale,1));
  try {
   GUI.color=new Color(0.04f,0.06f,0.10f,0.98f);GUI.DrawTexture(new Rect(200,990,680,780),Texture2D.whiteTexture);GUI.color=Color.white;
   GUI.Label(new Rect(230,1010,620,48),"Calibración · MAGICAL",title);
   GUI.Label(new Rect(230,1060,620,64),"4 beats de preparación + 10 golpes a 100 BPM. Sigue el audio con el mismo botón.",text);
   bool busy=phase==Phase.Arming||phase==Phase.Preparing||phase==Phase.Starting||phase==Phase.Running;
   if(!busy) {
    if(GUI.Button(new Rect(230,1130,70,42),"<",action))button=(button+7)%8;
    GUI.Label(new Rect(320,1130,350,42),"Botón del aro: "+(button+1),row);
    if(GUI.Button(new Rect(780,1130,70,42),">",action))button=(button+1)%8;
   } else GUI.Label(new Rect(230,1130,620,42),phase==Phase.Running?"Escucha y pulsa · botón "+(button+1):status,text);
   GUI.Label(new Rect(230,1180,620,32),"Negativo: antes · Positivo: después",text);
   var values=session==null?new double?[10]:session.Values;
   for(int i=0;i<10;i++) {
    int col=i/5,r=i%5;string result=values[i].HasValue?Signed(values[i].Value)+" ms":(phase==Phase.Results?"Omitido":"—");
    GUI.Label(new Rect(245+col*310,1220+r*43,300,40),string.Format("{0:00}    {1}",i+1,result),row);
   }
   if(session!=null && phase==Phase.Results) {
    string average=session.Average.HasValue?Signed(session.Average.Value)+" ms":"Sin promedio";
    GUI.Label(new Rect(230,1445,620,40),"Promedio: "+average+"   ("+session.Count+"/10)",title);
    string suggestion=session.Count==10?"B sugerido: "+Signed(TimingContract.SuggestB(currentB,session.Average.Value))+" · conserva A="+Signed(currentA):"Repite para completar los 10 golpes.";
    if(session.Count==10 && Math.Abs(currentB+session.Average.Value/TimingContract.FrameMs)>2) suggestion="Desfase fuera del rango B (±2.0). Revisa audio/A.";
    GUI.Label(new Rect(230,1490,620,38),suggestion,text);
    GUI.Label(new Rect(230,1530,620,50),"Medido con A="+Signed(currentA)+" y B="+Signed(currentB)+". "+status,text);
   } else GUI.Label(new Rect(230,1450,620,90),busy?"Audio, reloj de notas y entrada del juego. No cambies tu ajuste A entre medir y probar B.":status,text);
   GUI.Label(new Rect(230,1590,620,62),busy?"Midiendo: aro "+(button+1)+". Cancelar: Backspace / aro "+(PanelControls.CancelButton(button)+1)+". F9 cierra.":"Elegir: ←/→ o aro 8/1. Iniciar: Enter o aro 4. Cerrar: Backspace, aro 5 o F9.",text);
   if(GUI.Button(new Rect(230,1670,300,52),busy?"Cancelar (Backspace)":"Iniciar (Enter / aro 4)",action)) {
    if(busy)Cancel("Prueba cancelada.");else Begin();
   }
   if(GUI.Button(new Rect(550,1670,300,52),"Cerrar (F9)",action))Close(true);
  } finally {GUI.color=previousColor;GUI.matrix=previous;}
 }
}
