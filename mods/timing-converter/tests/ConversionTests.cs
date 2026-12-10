using System;
using RythmFun.Timing;
class ConversionTests {
 static int checks;
 static void Check(bool b,string m){checks++;if(!b)throw new Exception(m);}
 static void Near(double actual,double expected,string m){Check(Math.Abs(actual-expected)<0.000001,m);}
 static void Main(){
  var half=StepConversion.FromFrames(-0.05);
  Near(half.Milliseconds,-0.833333333333,"half-step milliseconds");
  Check(half.Steps==-1,"midpoint rounds away from zero, not an absolute B value");
  Near(half.DeltaB,-0.1,"one negative step");
  Check(StepConversion.FromFrames(-0.049).Steps==0,"below half step rounds to zero");
  Check(StepConversion.FromFrames(0.049).Steps==0,"positive small average rounds to zero");
  Check(StepConversion.FromFrames(0.05).Steps==1,"positive midpoint");
  Check(StepConversion.FromFrames(0.28).Steps==3,"photo TAP becomes three steps");
  Near(StepConversion.FromFrames(0.28).DeltaB,0.3,"photo TAP change in native units");
  Check(StepConversion.FromFrames(-1.44).Steps==-14,"slide arithmetic kept separate from recommendation");
  Check(StepConversion.FromMilliseconds(5).Steps==3,"milliseconds conversion matches Aqua frames");
  Check(StepConversion.FromFrames(0).Text=="0 pasos (0.0)","zero is explicit");
  Check(StepConversion.FromFrames(-0.05).Text=="-1 paso (-0.1)","singular and signed label");
  Check(StepConversion.FromFrames(0.28).Text=="+3 pasos (+0.3)","positive delta clearly labeled");
  bool failed=false;try{StepConversion.FromFrames(double.NaN);}catch(ArgumentOutOfRangeException){failed=true;}
  Check(failed,"invalid averages rejected");
  Console.WriteLine("PASS "+checks+" conversion checks");
 }
}
