using System;
namespace RythmFun.MagicalCalibration {
 public static class TimingContract {
  public const double FrameMs=16.666666;
  public const double IntervalMs=600;
  public const double FirstMeasuredMs=3400; // 1 second lead-in + 4 warmup beats.
  public const int BeatCount=10;
  public const int MusicStartWaitMs=91;
  public static double SuggestB(double current,double averageMs) {
   return Math.Max(-2,Math.Min(2,Math.Round((current+averageMs/FrameMs)*10,MidpointRounding.AwayFromZero)/10));
  }
 }
 public sealed class CalibrationSession {
  readonly double?[] values=new double?[TimingContract.BeatCount];
  bool finished;
  public double?[] Values { get { return (double?[])values.Clone(); } }
  public bool Finished {get{return finished;}}
  public int Count {get {int n=0;foreach(var v in values)if(v.HasValue)n++;return n;}}
  public double? Average {get {double sum=0;int n=0;foreach(var v in values)if(v.HasValue){sum+=v.Value;n++;}return n==0?(double?)null:sum/n;}}
  public int FindBeat(double effectiveTimeMs) {
   if(double.IsNaN(effectiveTimeMs)||double.IsInfinity(effectiveTimeMs))return -1;
   double slot=Math.Floor((effectiveTimeMs-TimingContract.FirstMeasuredMs+TimingContract.IntervalMs/2)/TimingContract.IntervalMs);
   return slot>=0 && slot<TimingContract.BeatCount?(int)slot:-1;
  }
  public bool Record(int beat,double judgedMs) {
   if(finished||beat<0||beat>=values.Length||values[beat].HasValue||double.IsNaN(judgedMs)||double.IsInfinity(judgedMs))return false;
   values[beat]=judgedMs;return true;
  }
  public bool Complete(double effectiveTimeMs) {
   if(effectiveTimeMs>=TimingContract.FirstMeasuredMs+(TimingContract.BeatCount-0.5)*TimingContract.IntervalMs)finished=true;
   return finished;
  }
 }
}
