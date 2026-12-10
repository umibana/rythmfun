using System;
using System.IO;
class GenerateBeat {
 static void Main(string[] args) {
  const int rate=48000, frames=460800; // 9.6 seconds, stereo PCM16.
  using(var w=new BinaryWriter(File.Create(args[0]))) {
   w.Write(System.Text.Encoding.ASCII.GetBytes("RIFF"));w.Write(36+frames*4);w.Write(System.Text.Encoding.ASCII.GetBytes("WAVEfmt "));
   w.Write(16);w.Write((short)1);w.Write((short)2);w.Write(rate);w.Write(rate*4);w.Write((short)4);w.Write((short)16);
   w.Write(System.Text.Encoding.ASCII.GetBytes("data"));w.Write(frames*4);
   for(int i=0;i<frames;i++) {
    int nearest=(i-48000)/28800; int local=i-48000-nearest*28800;
    double sample=0;
    if(i>=48000 && nearest>=0 && nearest<14 && local>=0 && local<1920) {
     double t=local/(double)rate;
     // A short percussive click with its onset exactly on the beat grid.
     sample=0.55*Math.Exp(-t*180)*Math.Sin(2*Math.PI*1500*t);
    }
    short value=(short)Math.Round(sample*32767);w.Write(value);w.Write(value);
   }
  }
  Console.WriteLine("14 clicks at 100 BPM; first onset 1000ms; measured onsets 3400..8800ms; PCM48k stereo");
 }
}
