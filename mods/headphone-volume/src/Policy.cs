using System;
namespace RythmFun.Headphones {
    public static class Policy {
        static readonly double[] SdvxDb={192,40,38,36,34,32,30,28.26,24,22,20,18,17,16,15,14,13,12,11,10,9,8,7,6,5,4,3,2,1,0,0};
        public static bool ValidChuni(float value) { return !float.IsNaN(value) && !float.IsInfinity(value) && value>=0 && value<=.6001f; }
        public static double SdvxGain(int level) {
            if(level<0 || level>30)throw new ArgumentOutOfRangeException("level");
            return level==0?0:Math.Pow(10,-SdvxDb[level]/20);
        }
        public static double TargetDb(double baseline,double gain,double minimum) {
            if(double.IsNaN(gain) || double.IsInfinity(gain) || gain<0)throw new ArgumentOutOfRangeException("gain");
            return gain<=0?minimum:Math.Max(minimum,Math.Min(baseline,baseline+20*Math.Log10(Math.Min(1,gain))));
        }
        public static bool Owns(float actual,float lastWritten) { return Math.Abs(actual-lastWritten)<.1f; }
    }
}
