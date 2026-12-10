using System;
using System.IO;
using System.Text;
using System.Diagnostics;
class AudioTests {
 static int checks;
 static void Check(bool b,string message){checks++;if(!b)throw new Exception(message);}
 static uint BE32(byte[] b,int o){return (uint)((b[o]<<24)|(b[o+1]<<16)|(b[o+2]<<8)|b[o+3]);}
 static int BE16(byte[] b,int o){return (b[o]<<8)|b[o+1];}
 static int Data(byte[] b){for(int p=12;p+8<b.Length;){int n=BitConverter.ToInt32(b,p+4);if(Encoding.ASCII.GetString(b,p,4)=="data")return p+8;p+=8+n+(n&1);}throw new Exception("Missing PCM data");}
 static void Main(string[] a) {
  var awb=File.ReadAllBytes(Path.Combine(a[0],"beat.awb"));
  Check(Encoding.ASCII.GetString(awb,0,4)=="AFS2","Native wave bank header");
  Check(awb[5]==4 && BitConverter.ToUInt32(awb,8)==1,"One waveform with 32bit offsets");
  int align=BitConverter.ToUInt16(awb,12),start=(int)BitConverter.ToUInt32(awb,18),end=(int)BitConverter.ToUInt32(awb,22);
  start=(start+align-1)/align*align;
  var hca=new byte[end-start];Array.Copy(awb,start,hca,0,hca.Length);
  Check((hca[0]&127)=='H' && (hca[1]&127)=='C' && (hca[2]&127)=='A',"Native HCA encoding");
  Check(hca[12]==2 && ((hca[13]<<16)|(hca[14]<<8)|hca[15])==48000,"Stereo 48k sample rate");
  int delay=BE16(hca,20),padding=BE16(hca,22);
  Check(BE32(hca,16)*1024-delay-padding==460800,"HCA preserves source duration after encoder delay/padding");
  var inner=Path.Combine(a[0],"beat.hca");File.WriteAllBytes(inner,hca);
  string decoded=Path.Combine(a[0],"decoded.wav");
  var process=Process.Start(new ProcessStartInfo(a[1],"-hide_banner -loglevel error -y -i \""+inner+"\" -acodec pcm_s16le \""+decoded+"\""){UseShellExecute=false,CreateNoWindow=true});
  process.WaitForExit();Check(process.ExitCode==0,"Decode encoded native audio");
  var pcm=File.ReadAllBytes(decoded);int data=Data(pcm),frameCount=(pcm.Length-data)/4;
  // ffmpeg retains HCA encoder delay; native format metadata explicitly declares it.
  for(int beat=0;beat<14;beat++) {
   int expected=48000+beat*28800+delay,first=-1;
   for(int i=expected-800;i<Math.Min(frameCount,expected+800);i++)
    if(Math.Abs((int)BitConverter.ToInt16(pcm,data+i*4))>500){first=i;break;}
   Check(first>=expected-800 && first<=expected+800,"Encoded beat onset "+beat+" changed by >one native 60Hz frame beyond declared codec delay");
  }
  Console.WriteLine("PASS "+checks+" encoded audio checks; HCA declares "+delay+" delay samples and "+padding+" padding samples");
 }
}
