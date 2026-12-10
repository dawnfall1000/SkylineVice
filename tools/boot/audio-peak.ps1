# Samples the Windows audio-session peak meter of a process while it runs, to check that a boot
# actually produces sound (the meter reads what the session renders to the default output device).
#   pwsh tools/boot/audio-peak.ps1 -Name kyty_emulator -Seconds 120 -IntervalMs 500 -Out target/<prefix>-audio.tsv
# Output: TSV  t_ms <tab> pid <tab> peak (0..1, maximum over the process's sessions; -1 = no session).
# Waits up to -WaitSeconds for the process to appear; stops early when it exits.
param(
  [string]$Name = 'kyty_emulator',
  [int]$Seconds = 120,
  [int]$IntervalMs = 500,
  [int]$WaitSeconds = 60,
  [string]$Out = ''
)
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
namespace SvAudio {
  [ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class MMDeviceEnumerator {}
  [ComImport, Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IMMDeviceEnumerator {
    int EnumAudioEndpoints(int flow, int mask, out IntPtr devices);
    int GetDefaultAudioEndpoint(int flow, int role, out IMMDevice device);
  }
  [ComImport, Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IMMDevice {
    int Activate(ref Guid iid, int clsctx, IntPtr activationParams, [MarshalAs(UnmanagedType.IUnknown)] out object iface);
  }
  [ComImport, Guid("77AA99A0-1BD6-484F-8BC7-2C654C9A9B6F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IAudioSessionManager2 {
    int GetAudioSessionControl(IntPtr a, int b, out IntPtr c);
    int GetSimpleAudioVolume(IntPtr a, int b, out IntPtr c);
    int GetSessionEnumerator(out IAudioSessionEnumerator e);
  }
  [ComImport, Guid("E2F5BB11-0570-40CA-ACDD-3AA01277DEE8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IAudioSessionEnumerator {
    int GetCount(out int count);
    int GetSession(int index, [MarshalAs(UnmanagedType.IUnknown)] out object session);
  }
  [ComImport, Guid("BFB7FF88-7239-4FC9-8FA2-07C950BE9C6D"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IAudioSessionControl2 {
    int GetState(out int state);
    int GetDisplayName(out IntPtr name);
    int SetDisplayName(IntPtr name, IntPtr ctx);
    int GetIconPath(out IntPtr path);
    int SetIconPath(IntPtr path, IntPtr ctx);
    int GetGroupingParam(out Guid g);
    int SetGroupingParam(ref Guid g, IntPtr ctx);
    int RegisterAudioSessionNotification(IntPtr n);
    int UnregisterAudioSessionNotification(IntPtr n);
    int GetSessionIdentifier(out IntPtr id);
    int GetSessionInstanceIdentifier(out IntPtr id);
    int GetProcessId(out uint pid);
  }
  [ComImport, Guid("C02216F6-8C67-4B5B-9D00-D008E73E0064"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IAudioMeterInformation {
    int GetPeakValue(out float peak);
  }
  public static class Meter {
    // Maximum current peak over all render sessions of `pid` on the default output; -1 when it has none.
    public static float Peak(uint pid) {
      var en = (IMMDeviceEnumerator)new MMDeviceEnumerator();
      IMMDevice dev;
      Marshal.ThrowExceptionForHR(en.GetDefaultAudioEndpoint(0, 1, out dev));
      Guid iid = typeof(IAudioSessionManager2).GUID;
      object o;
      Marshal.ThrowExceptionForHR(dev.Activate(ref iid, 23, IntPtr.Zero, out o));
      IAudioSessionEnumerator se;
      Marshal.ThrowExceptionForHR(((IAudioSessionManager2)o).GetSessionEnumerator(out se));
      int n; se.GetCount(out n);
      float best = -1f;
      for (int i = 0; i < n; i++) {
        object s; if (se.GetSession(i, out s) != 0) continue;
        uint p; if (((IAudioSessionControl2)s).GetProcessId(out p) < 0 || p != pid) continue;
        float v; if (((IAudioMeterInformation)s).GetPeakValue(out v) == 0 && v > best) best = v;
      }
      return best;
    }
  }
}
'@

$deadline = (Get-Date).AddSeconds($WaitSeconds)
$proc = $null
while (-not $proc -and (Get-Date) -lt $deadline) {
  $proc = Get-Process -Name $Name -ErrorAction SilentlyContinue | Select-Object -First 1
  if (-not $proc) { Start-Sleep -Milliseconds 200 }
}
if (-not $proc) { Write-Error "process $Name did not appear within $WaitSeconds s"; exit 2 }

$sw = [Diagnostics.Stopwatch]::StartNew()
$lines = [Collections.Generic.List[string]]::new()
$lines.Add("t_ms`tpid`tpeak")
while ($sw.Elapsed.TotalSeconds -lt $Seconds -and -not $proc.HasExited) {
  $peak = [SvAudio.Meter]::Peak([uint32]$proc.Id)
  $lines.Add(("{0}`t{1}`t{2:F4}" -f [int]$sw.ElapsedMilliseconds, $proc.Id, $peak))
  Start-Sleep -Milliseconds $IntervalMs
}
if ($Out) { Set-Content -Path $Out -Value $lines -Encoding ascii } else { $lines }
