param([switch]$SelfTest)
$ErrorActionPreference='Stop'
Add-Type -TypeDefinition @"
using System;
using System.IO;
using System.Linq;
using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Threading;
using Microsoft.Win32.SafeHandles;
public sealed class SupernovaSkipConfig : IDisposable {
 [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
 static extern SafeFileHandle CreateFileW(string p,uint a,uint s,IntPtr security,uint creation,uint flags,IntPtr template);
 readonly FileStream stream;
 byte[] key;
 byte nonce=37;
 // Public command-channel key from the author's Toolkit, not a user credential.
 static readonly byte[] shared={7,8,12,67,54,87,89,54,32,12,9,0,0,0,0,0};
 public SupernovaSkipConfig(string path) {
  var h=CreateFileW(path,0xc0000000,3,IntPtr.Zero,3,0x40000000,IntPtr.Zero);
  if(h.IsInvalid) { h.Dispose(); throw new Win32Exception(Marshal.GetLastWin32Error()); }
  stream=new FileStream(h,FileAccess.ReadWrite,65,true);
  try {
   byte[] challenge=new byte[16]; RandomNumberGenerator.Fill(challenge);
   key=Crypt(shared,challenge,true);
   var reply=Exchange(Frame(1,nonce,challenge),false);
   Validate(reply,1,nonce);
  } catch { stream.Dispose(); throw; }
 }
 static byte[] Crypt(byte[] k,byte[] b,bool enc) {
  using(var aes=Aes.Create()) {
   aes.Key=k; aes.Mode=CipherMode.ECB; aes.Padding=PaddingMode.None;
   using(var t=enc?aes.CreateEncryptor():aes.CreateDecryptor()) return t.TransformFinalBlock(b,0,b.Length);
  }
 }
 public static byte[] Frame(byte command,byte n,byte[] payload) {
  if(payload.Length>60) throw new ArgumentException("Payload too long");
  byte[] f=new byte[64]; f[0]=(byte)(2+payload.Length); f[1]=command; f[2]=n;
  Array.Copy(payload,0,f,3,payload.Length);
  int sum=0; for(int i=1;i<=f[0];i++) sum+=f[i]; f[63]=(byte)(sum&255); return f;
 }
 static void Validate(byte[] f,byte command,byte n) {
  if(f.Length!=64 || f[0]<2 || f[0]>62 || f[1]!=command || f[2]!=n) throw new IOException("Unexpected command reply");
  int sum=0; for(int i=1;i<=f[0];i++) sum+=f[i];
  if(f[63]!=(byte)(sum&255)) throw new IOException("Bad command checksum");
 }
 byte[] Exchange(byte[] frame,bool encrypt) {
  byte[] payload=encrypt?Crypt(key,frame,true):frame;
  byte[] packet=new byte[65]; Array.Copy(payload,0,packet,1,64);
  using(var cancel=new CancellationTokenSource(5000)) {
   stream.WriteAsync(packet,0,65,cancel.Token).GetAwaiter().GetResult();
   int count=0;
   while(count<65) {
    int n=stream.ReadAsync(packet,count,65-count,cancel.Token).GetAwaiter().GetResult();
    if(n==0) throw new IOException("Command channel disconnected"); count+=n;
   }
  }
  if(packet[0]!=0) throw new IOException("Wrong HID report ID");
  return Crypt(key,packet.Skip(1).ToArray(),false);
 }
 byte[] Request(byte[] payload) {
  nonce++;
  byte[] reply=Exchange(Frame(0x43,nonce,payload),true);
  Validate(reply,0x43,nonce);
  return reply.Skip(3).Take(reply[0]-2).ToArray();
 }
 byte[] ReadButtons() {
  byte[] r=Request(new byte[]{0});
  if(r.Length!=16 || r[0]!=0) throw new IOException("Invalid button settings");
  return r.Skip(1).ToArray();
 }
 public static byte[] Prepare(byte[] before) {
  if(before.Length!=15) throw new ArgumentException("Expected 15 settings bytes");
  if(!before.Take(5).SequenceEqual(new byte[]{0,2,0,0,0}) && !before.Take(5).SequenceEqual(new byte[]{128,0,0,0,0}))
   throw new InvalidOperationException("FN1 is customized; no settings changed");
  byte[] after=(byte[])before.Clone(); after[0]=128; after[1]=0; return after;
 }
 public void Apply(string backupPath) {
  byte[] before=ReadButtons(),after=Prepare(before);
  if(!File.Exists(backupPath)) File.WriteAllText(backupPath,"["+String.Join(",",before)+"]");
  if(before.SequenceEqual(after)) return;
  byte[] payload=new byte[17]; payload[0]=1; Array.Copy(after,0,payload,1,15); payload[16]=1;
  var reply=Request(payload);
  if(reply.Length!=1 || reply[0]!=1) throw new IOException("Button assignment rejected");
  if(!ReadButtons().SequenceEqual(after)) throw new IOException("Button assignment verification failed");
 }
 public void Dispose() { stream.Dispose(); }
}
"@
if($SelfTest) {
  $before=[byte[]](0,2,0,0,0,64,0,0,0,0,0,0,0,0,0)
  $after=[SupernovaSkipConfig]::Prepare($before)
  if($after[0] -ne 128 -or $after[1] -ne 0 -or $before[1] -ne 2 -or (($after[5..14] -join ',') -ne ($before[5..14] -join ','))) { throw 'Button settings regression' }
  $custom=[byte[]](32,0,0,0,0,64,0,0,0,0,0,0,0,0,0)
  $rejected=$false; try { [SupernovaSkipConfig]::Prepare($custom) | Out-Null } catch { $rejected=$true }
  if(!$rejected) { throw 'Custom FN1 must not be overwritten' }
  $frame=[SupernovaSkipConfig]::Frame(0x43,37,[byte[]](0))
  if($frame[0] -ne 3 -or $frame[1] -ne 67 -or $frame[2] -ne 37 -or $frame[63] -ne 104) { throw 'Command frame regression' }
  'PASS: skip settings remove TEST, preserve FN2/chord, retain backup input, reject custom FN1, and match Toolkit frame layout. No device opened.'
  exit 0
}
$result='C:/Users/Lost/Downloads/Tasoller-Supernova/skip-config-result.json'
try {
 if(Get-Process -Name rythmfunlauncher,chusanApp,amdaemon -ErrorAction SilentlyContinue) { throw 'Close the launcher and game before applying button settings' }
 $device=Get-PnpDevice -PresentOnly | Where-Object { $_.InstanceId -like 'USB\VID_0CA3&PID_0021&MI_01\*' }
 if(@($device).Count -ne 1) { throw 'Expected one Supernova command interface' }
 $description=(Get-PnpDeviceProperty -InstanceId $device.InstanceId -KeyName DEVPKEY_Device_BusReportedDeviceDesc).Data
 if($description -notlike 'Supernova*') { throw 'Not a Supernova controller' }
 $class='HKLM:\SYSTEM\CurrentControlSet\Control\DeviceClasses\{4d1e55b2-f16f-11cf-88cb-001111000030}'
 $presentHid=@(Get-PnpDevice -PresentOnly -Class HIDClass | Where-Object { $_.InstanceId -like 'HID\VID_0CA3&PID_0021&MI_01\*' })
 if($presentHid.Count -ne 1) { throw 'Expected one present Supernova command HID' }
 $prefix='##?#'+$presentHid[0].InstanceId.Replace('\','#')+'#'
 $keys=@(Get-ChildItem -LiteralPath $class | Where-Object { $_.PSChildName.StartsWith($prefix,[StringComparison]::OrdinalIgnoreCase) })
 if($keys.Count -ne 1) { throw 'Expected one HID command path' }
 $path=$keys[0].PSChildName -replace '^##\?#','\\?\'
 $channel=[SupernovaSkipConfig]::new($path)
 try { $channel.Apply('C:/Users/Lost/Downloads/Tasoller-Supernova/fn-buttons-before-skip.json') } finally { $channel.Dispose() }
 @{Success=$true;FN1='1P bit 7 (unwired): launcher skip';AppliedAt=(Get-Date -Format o)} | ConvertTo-Json | Set-Content -LiteralPath $result
} catch {
 @{Success=$false;Error=$_.Exception.Message} | ConvertTo-Json | Set-Content -LiteralPath $result
 exit 1
}
