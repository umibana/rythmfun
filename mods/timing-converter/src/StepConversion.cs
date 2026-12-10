using System;
using System.Globalization;
namespace RythmFun.Timing {
 public struct StepResult {
  public double Frames,Milliseconds;
  public int Steps;
  public double DeltaB {get{return Steps/10.0;}}
  public string Text {get {
   return Steps.ToString("+0;-0;0",CultureInfo.InvariantCulture)+(Math.Abs(Steps)==1?" paso (":" pasos (")+DeltaB.ToString("+0.0;-0.0;0.0",CultureInfo.InvariantCulture)+")";
  }}
 }
 public static class StepConversion {
  public static StepResult FromFrames(double frames) {
   if(double.IsNaN(frames)||double.IsInfinity(frames)||Math.Abs(frames)>1000000)throw new ArgumentOutOfRangeException("frames");
   return new StepResult {Frames=frames,Milliseconds=frames/0.06,Steps=(int)Math.Round(frames*10,MidpointRounding.AwayFromZero)};
  }
  public static StepResult FromMilliseconds(double milliseconds) {return FromFrames(milliseconds*0.06);}
 }
}
