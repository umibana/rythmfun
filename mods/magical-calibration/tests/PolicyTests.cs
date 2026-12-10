using System;
using RythmFun.MagicalCalibration;
class PolicyTests {
 static int checks;
 static void Check(bool condition,string message) { checks++; if(!condition)throw new Exception(message); }
 static void Near(double actual,double expected,string message) { Check(Math.Abs(actual-expected)<0.001,message+": "+actual); }
 static void Main() {
  var s=new CalibrationSession();
  Check(s.Count==0 && !s.Average.HasValue,"no invented average");
  Check(s.FindBeat(1000)==-1,"warmup excluded");
  Check(s.FindBeat(3099)==-1,"before first window");
  Check(s.FindBeat(3100)==0,"early half-window included");
  Check(s.FindBeat(3400)==0,"first target");
  Check(s.FindBeat(3699)==0 && s.FindBeat(3700)==1,"half-open neighboring windows");
  Check(s.FindBeat(9099)==9 && s.FindBeat(9100)==-1,"last window");
  Check(s.FindBeat(double.NaN)==-1 && s.FindBeat(double.PositiveInfinity)==-1,"invalid clocks rejected");
  Check(s.Record(0,-12),"early hit accepted");
  Check(!s.Record(0,65),"duplicate cannot replace hit");
  Check(s.Record(1,20),"late hit accepted");
  Near(s.Values[0].Value,-12,"negative early preserved");
  Near(s.Average.Value,4,"signed average");
  Check(!s.Record(-1,0) && !s.Record(10,0) && !s.Record(2,double.NaN),"invalid hits ignored");
  Check(!s.Complete(9099),"wait through last window");
  Check(s.Complete(9100),"finish despite omitted beats");
  Check(s.Count==2 && !s.Values[2].HasValue,"misses excluded from count");
  Check(!s.Record(2,0),"completed test immutable");
  Near(s.Average.Value,4,"misses do not become zeros");
  var all=new CalibrationSession();
  for(int i=0;i<10;i++)Check(all.Record(i,16.666666),"ten individual hits");
  Near(all.Average.Value,16.666666,"ten average");
  Near(TimingContract.SuggestB(0,16.666666),1,"late means increase B by one frame");
  Near(TimingContract.SuggestB(0.3,-16.666666),-0.7,"early means decrease B");
  Near(TimingContract.SuggestB(0,2),0.1,"quantize native tenths of frame");
  Near(TimingContract.SuggestB(1.9,100),2,"upper native limit");
  Near(TimingContract.SuggestB(-1.9,-100),-2,"lower native limit");
  Console.WriteLine("PASS "+checks+" calibration checks");
 }
}
