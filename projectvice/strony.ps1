# Opens the installed launcher, clicks its own tabs by name (UI Automation, own window only), photographs each and closes it.
param([string[]]$Karty = @('System', 'Zapisy', 'Mody'), [string]$Szer = '', [string]$Katalog = (Resolve-Path "$PSScriptRoot\..\..\VODKA-RDNA").Path)
$r = $Katalog; Add-Type -AssemblyName System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type 'using System;using System.Runtime.InteropServices;public static class W4{[DllImport("user32.dll")]public static extern bool PrintWindow(IntPtr h,IntPtr d,uint f);[DllImport("user32.dll")]public static extern bool GetWindowRect(IntPtr h,out R r);[DllImport("user32.dll")]public static extern bool SetWindowPos(IntPtr h,IntPtr a,int x,int y,int w,int g,uint f);public struct R{public int L,T,Rr,B;}}'
$p = Start-Process "$r\ProjectVice-Launcher.exe" -WorkingDirectory $r -PassThru; $n = 0
while ($p.MainWindowTitle -ne 'ProjectVice' -and $n++ -lt 200) { Start-Sleep -Milliseconds 30; $p.Refresh() }; Start-Sleep 5; $p.Refresh(); $h = $p.MainWindowHandle
if ($Szer) { $w, $g = $Szer -split 'x'; [void][W4]::SetWindowPos($h, [IntPtr]::Zero, 0, 0, $w, $g, 0x16); Start-Sleep 1 }
function Shot($name) { $q = New-Object W4+R; [void][W4]::GetWindowRect($h, [ref]$q); $b = New-Object Drawing.Bitmap ($q.Rr - $q.L), ($q.B - $q.T); $g = [Drawing.Graphics]::FromImage($b); $d = $g.GetHdc(); [void][W4]::PrintWindow($h, $d, 2); $g.ReleaseHdc($d); $b.Save("$PSScriptRoot\strona-$name.png"); "$name $($b.Width)x$($b.Height)" }
$root = [Windows.Automation.AutomationElement]::FromHandle($h)
foreach ($k in $Karty) { $c = New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::NameProperty), $k; $found = $root.FindAll('Descendants', $c) | Where-Object { $_.Current.ControlType.ProgrammaticName -in 'ControlType.TabItem', 'ControlType.Button' -and $_.Current.IsEnabled } | Select-Object -First 1
  if (-not $found) { $c = New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::AutomationIdProperty), "tab-$k"; $found = $root.FindFirst('Descendants', $c) }; if (-not $found) { "$k : nie znaleziono"; continue }; $pat = $null
  if ($found.TryGetCurrentPattern([Windows.Automation.InvokePattern]::Pattern, [ref]$pat)) { $pat.Invoke() } elseif ($found.TryGetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern, [ref]$pat)) { $pat.Select() } else { "$k : bez klikniecia" }
  Start-Sleep -Milliseconds 1500; Shot $k }
$p.Refresh(); [void]$p.CloseMainWindow(); [void]$p.WaitForExit(6000); "zamkniety: $($p.HasExited)"
