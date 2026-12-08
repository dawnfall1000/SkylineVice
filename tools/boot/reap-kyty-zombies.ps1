Add-Type @"
using System; using System.Runtime.InteropServices;
public static class K { [DllImport("kernel32.dll",SetLastError=true)] public static extern IntPtr OpenThread(uint a,bool b,uint id);
[DllImport("kernel32.dll",SetLastError=true)] public static extern bool TerminateThread(IntPtr h,uint c);
[DllImport("kernel32.dll")] public static extern bool CloseHandle(IntPtr h); }
"@
foreach($p in Get-Process kyty_emulator -ErrorAction SilentlyContinue | Where-Object { $_.HasExited -and $_.Threads.Count -eq 1 }) {
  $tid=$p.Threads[0].Id; $h=[K]::OpenThread(1,$false,[uint32]$tid)
  if($h -eq [IntPtr]::Zero){ "pid $($p.Id) tid $tid open failed $([Runtime.InteropServices.Marshal]::GetLastWin32Error())"; continue }
  $ok=[K]::TerminateThread($h,1); "pid $($p.Id) tid $tid terminate=$ok err=$([Runtime.InteropServices.Marshal]::GetLastWin32Error())"; [void][K]::CloseHandle($h)
}
Start-Sleep 3
Get-Process kyty_emulator -ErrorAction SilentlyContinue | Select-Object Id,StartTime | Format-Table -HideTableHeaders
"freeVirtGB {0:N1}" -f ((Get-CimInstance Win32_OperatingSystem).FreeVirtualMemory/1MB)
