# Opens the installed launcher, photographs its own window only (splash at several times, then the page) and closes it.
param([int[]]$Po = @(900, 1700, 2600, 9000)); $r = "$PSScriptRoot\..\..\VODKA-RDNA"; $r = (Resolve-Path $r).Path
Add-Type -AssemblyName System.Drawing; Add-Type 'using System;using System.Runtime.InteropServices;public static class W3{[DllImport("user32.dll")]public static extern bool PrintWindow(IntPtr h,IntPtr d,uint f);[DllImport("user32.dll")]public static extern bool GetWindowRect(IntPtr h,out R r);public struct R{public int L,T,Rr,B;}}'
$p = Start-Process "$r\ProjectVice-Launcher.exe" -WorkingDirectory $r -PassThru; $n = 0
while ($p.MainWindowTitle -ne 'ProjectVice' -and $n++ -lt 200) { Start-Sleep -Milliseconds 30; $p.Refresh() }; $w = [Diagnostics.Stopwatch]::StartNew()
foreach ($t in $Po) { $s = $t - $w.ElapsedMilliseconds; if ($s -gt 0) { Start-Sleep -Milliseconds $s }; $p.Refresh(); $q = New-Object W3+R; [void][W3]::GetWindowRect($p.MainWindowHandle, [ref]$q); $b = New-Object Drawing.Bitmap ($q.Rr - $q.L), ($q.B - $q.T); $g = [Drawing.Graphics]::FromImage($b); $d = $g.GetHdc(); [void][W3]::PrintWindow($p.MainWindowHandle, $d, 2); $g.ReleaseHdc($d); $b.Save("$PSScriptRoot\zdjecie-$t.png"); "$t -> $($w.ElapsedMilliseconds) ms" }
$p.Refresh(); [void]$p.CloseMainWindow(); [void]$p.WaitForExit(6000); "zamkniety: $($p.HasExited)"
