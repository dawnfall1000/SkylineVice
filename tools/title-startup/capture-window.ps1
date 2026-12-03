<#
.SYNOPSIS
  Screenshot the title's SDL3 window for menu acceptance evidence.

.DESCRIPTION
  Finds the largest visible top-level window of a process (the SDL3 window of
  retail.exe), optionally waits for a MENU_ marker in the boot log plus N
  seconds, then writes a PNG and a JSON receipt next to it.

  Capture order (never takes focus, so SDL pad input stays foreground):
    1. PrintWindow with PW_RENDERFULLCONTENT (asks DWM for the composed window,
       works for flip-model Vulkan/DXGI swapchains on Windows 10/11).
    2. Fallback: CopyFromScreen of the DWM extended frame bounds. Needs the
       window on screen and not covered by another window.
  A capture is rejected as blank when fewer than 0.5 percent of sampled pixels
  differ from the first sampled pixel (all black or one flat color). The receipt
  records which method produced the file and the blank statistics, so a flat
  frame is never reported as a menu capture.

.EXAMPLE
  # Wait for the first present after a nonempty UI draw, wait 5 s, capture.
  pwsh tools/title-startup/capture-window.ps1 -ProcessName retail `
      -MarkerLog target/ps5-menu-r4.log -MarkerPattern 'MENU_PRESENT_AFTER_UI_DRAW' `
      -DelaySeconds 5 -OutPath target/menu-capture/r4.png

.EXAMPLE
  # Runner usage: start in the background right after launching cdb.
  Start-Process pwsh -ArgumentList '-NoProfile','-File','tools/title-startup/capture-window.ps1',
      '-ProcessName','retail','-MarkerLog','target/ps5-menu-r4.log','-DelaySeconds','5',
      '-Count','3','-IntervalSeconds','5','-OutPath','target/menu-capture/r4.png'

  Exit codes: 0 captured and not blank, 2 no window or marker timeout,
  3 every method produced a blank image, 4 bad arguments.
#>
param(
    [string]$ProcessName = 'retail',
    [int]$ProcessId = 0,
    [string]$MarkerLog,
    [string]$MarkerPattern = 'MENU_UI_DRAW_AFTER_ASSET|MENU_PRESENT_AFTER_UI_DRAW',
    [double]$DelaySeconds = 5,
    [double]$TimeoutSeconds = 900,
    [int]$Count = 1,
    [double]$IntervalSeconds = 5,
    [string]$OutPath = 'target/menu-capture/capture.png',
    [string]$TitleLike = ''
)
$ErrorActionPreference = 'Stop'
if ($Count -lt 1) { Write-Error 'Count must be at least 1'; exit 4 }

Add-Type -AssemblyName System.Drawing
$drawingRefs = @([System.Drawing.Bitmap].Assembly.Location, [System.Drawing.Size].Assembly.Location)
if ($PSVersionTable.PSEdition -eq 'Core') {
    $drawingRefs += @('System.Collections', 'System.Runtime', 'System.Linq', 'System.Drawing.Primitives')
    $drawingRefs += @([AppDomain]::CurrentDomain.GetAssemblies() |
        Where-Object { $_.GetName().Name -like 'System.Private.Windows.*' -and $_.Location } |
        ForEach-Object { $_.Location })
} else {
    $drawingRefs += @('System.Core')
}
Add-Type -ReferencedAssemblies $drawingRefs -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
using System.Text;

public static class SkylineWindowCapture {
    delegate bool EnumProc(IntPtr h, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc p, IntPtr l);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] static extern bool IsIconic(IntPtr h);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll")] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr h, IntPtr dc, uint flags);
    [DllImport("user32.dll")] static extern bool SetProcessDpiAwarenessContext(IntPtr v);
    [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr h, ref POINT p);
    [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out RECT r, int size);
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }

    public static void Init() { try { SetProcessDpiAwarenessContext(new IntPtr(-4)); } catch { } }

    public class Info { public IntPtr Handle; public uint Pid; public string Title; public string Class; public int W, H; }

    public static List<Info> Windows(uint[] pids) {
        var list = new List<Info>();
        EnumWindows((h, l) => {
            uint pid; GetWindowThreadProcessId(h, out pid);
            if (Array.IndexOf(pids, pid) < 0 || !IsWindowVisible(h)) return true;
            RECT r; if (!GetClientRect(h, out r)) return true;
            int w = r.R - r.L, hh = r.B - r.T;
            if (w < 64 || hh < 64) return true;
            var t = new StringBuilder(256); GetWindowText(h, t, 256);
            var c = new StringBuilder(256); GetClassName(h, c, 256);
            list.Add(new Info { Handle = h, Pid = pid, Title = t.ToString(), Class = c.ToString(), W = w, H = hh });
            return true;
        }, IntPtr.Zero);
        return list;
    }

    public static bool Minimized(IntPtr h) { return IsIconic(h); }

    // Returns flatness: fraction of sampled pixels that differ from the first sample.
    public static double Differing(Bitmap b) {
        int n = 0, diff = 0; int first = 0; bool have = false;
        int sx = Math.Max(1, b.Width / 64), sy = Math.Max(1, b.Height / 64);
        for (int y = 0; y < b.Height; y += sy) for (int x = 0; x < b.Width; x += sx) {
            int p = b.GetPixel(x, y).ToArgb() & 0xFFFFFF;
            if (!have) { first = p; have = true; }
            n++; if (p != first) diff++;
        }
        return n == 0 ? 0.0 : (double)diff / n;
    }

    public static Bitmap ViaPrintWindow(IntPtr h, int w, int hh) {
        var bmp = new Bitmap(w, hh, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(bmp)) {
            IntPtr dc = g.GetHdc();
            try { if (!PrintWindow(h, dc, 0x3)) { g.ReleaseHdc(dc); bmp.Dispose(); return null; } }
            finally { try { g.ReleaseHdc(dc); } catch { } }
        }
        return bmp;
    }

    public static Bitmap ViaScreen(IntPtr h, int w, int hh) {
        var p = new POINT { X = 0, Y = 0 };
        if (!ClientToScreen(h, ref p)) return null;
        var bmp = new Bitmap(w, hh, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(bmp)) g.CopyFromScreen(p.X, p.Y, 0, 0, new Size(w, hh));
        return bmp;
    }
}
'@

[SkylineWindowCapture]::Init()

# Resolve target pids.
function Get-TargetPids {
    if ($ProcessId -gt 0) { return @($ProcessId) }
    @(Get-Process -Name $ProcessName -ErrorAction SilentlyContinue | ForEach-Object { $_.Id })
}

$deadline = (Get-Date).AddSeconds($TimeoutSeconds)

# Marker wait. The log is written by cdb, so open it shared and rescan from the start.
if ($MarkerLog) {
    $matched = $false
    while ((Get-Date) -lt $deadline) {
        if (Test-Path -LiteralPath $MarkerLog) {
            try {
                $fs = [System.IO.File]::Open((Resolve-Path -LiteralPath $MarkerLog).Path, 'Open', 'Read', 'ReadWrite')
                $sr = New-Object System.IO.StreamReader($fs)
                $text = $sr.ReadToEnd(); $sr.Dispose(); $fs.Dispose()
                if ($text -match $MarkerPattern) { $matched = $true; $markerLine = ($text -split "`n" | Where-Object { $_ -match $MarkerPattern } | Select-Object -First 1); break }
            } catch { }
        }
        Start-Sleep -Milliseconds 500
    }
    if (-not $matched) { Write-Output "CAPTURE_MARKER_TIMEOUT pattern=$MarkerPattern"; exit 2 }
    Write-Output ("CAPTURE_MARKER_SEEN " + $markerLine.Trim())
    Start-Sleep -Milliseconds ([int]($DelaySeconds * 1000))
} elseif ($DelaySeconds -gt 0) {
    Start-Sleep -Milliseconds ([int]($DelaySeconds * 1000))
}

$outFull = [System.IO.Path]::GetFullPath($OutPath)
New-Item -ItemType Directory -Force -Path ([System.IO.Path]::GetDirectoryName($outFull)) | Out-Null
$stem = [System.IO.Path]::Combine([System.IO.Path]::GetDirectoryName($outFull), [System.IO.Path]::GetFileNameWithoutExtension($outFull))
$exit = 0
for ($i = 0; $i -lt $Count; $i++) {
    if ($i -gt 0) { Start-Sleep -Milliseconds ([int]($IntervalSeconds * 1000)) }
    $pids = [uint32[]]@(Get-TargetPids | ForEach-Object { [uint32]$_ })
    $wins = [SkylineWindowCapture]::Windows($pids)
    if ($TitleLike) { $wins = @($wins | Where-Object { $_.Title -like $TitleLike }) }
    $win = $wins | Sort-Object { $_.W * $_.H } -Descending | Select-Object -First 1
    if (-not $win) { Write-Output 'CAPTURE_NO_WINDOW'; $exit = 2; continue }
    $path = if ($Count -eq 1) { $outFull } else { '{0}-{1:D2}.png' -f $stem, $i }
    $method = $null; $bmp = $null; $diff = 0.0
    if (-not [SkylineWindowCapture]::Minimized($win.Handle)) {
        $bmp = [SkylineWindowCapture]::ViaPrintWindow($win.Handle, $win.W, $win.H)
        if ($bmp) { $diff = [SkylineWindowCapture]::Differing($bmp); $method = 'PrintWindow' }
    }
    if ((-not $bmp) -or $diff -lt 0.005) {
        $first = $diff
        if ($bmp) { $bmp.Dispose() }
        $bmp = if ([SkylineWindowCapture]::Minimized($win.Handle)) { $null } else { [SkylineWindowCapture]::ViaScreen($win.Handle, $win.W, $win.H) }
        if ($bmp) { $diff = [SkylineWindowCapture]::Differing($bmp); $method = 'CopyFromScreen' } else { $diff = $first }
    }
    if (-not $bmp) { Write-Output 'CAPTURE_FAILED window minimized or not capturable'; $exit = 3; continue }
    $blank = $diff -lt 0.005
    $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png); $bmp.Dispose()
    $receipt = [ordered]@{
        path = $path; method = $method; pid = $win.Pid; title = $win.Title; class = $win.Class
        width = $win.W; height = $win.H; differing_pixel_fraction = [math]::Round($diff, 4); blank = $blank
        marker_pattern = $MarkerPattern; marker_line = $(if ($markerLine) { $markerLine.Trim() } else { $null })
        captured_utc = (Get-Date).ToUniversalTime().ToString('o')
    }
    $receipt | ConvertTo-Json | Set-Content -LiteralPath ([System.IO.Path]::ChangeExtension($path, 'json')) -Encoding utf8
    Write-Output ("CAPTURE_{0} method={1} {2}x{3} differing={4} path={5}" -f $(if ($blank) { 'BLANK' } else { 'OK' }), $method, $win.W, $win.H, [math]::Round($diff, 4), $path)
    if ($blank) { $exit = 3 }
}
exit $exit
