# Puts the built launcher and the renamed engine into VODKA-RDNA. The old programs and config go to kopia-vodka; saves, settings and cache stay.
$ErrorActionPreference = 'Stop'; $p = Split-Path -Parent (Split-Path -Parent $PSScriptRoot); $out = "$p\VODKA-RDNA"; $old = "$out\kopia-vodka"
if (Get-Process vodka, vodka-launcher, vodka-znver5, ProjectVice, ProjectVice-Launcher -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "$out\*" }) { throw 'the game or the launcher is running' }
$new = "$PSScriptRoot\..\launcher\src-tauri\target-wydanie\release\larp-launcher.exe"; if (-not (Test-Path $new)) { throw 'launcher not built' }
New-Item -ItemType Directory -Force $old | Out-Null
if (-not (Test-Path "$old\launcher-config.json")) { Copy-Item "$out\launcher-config.json" $old }
$engine = "$PSScriptRoot\..\target-wydanie\release\vodka.exe"; if (-not (Test-Path $engine)) { throw 'engine not built' }; Copy-Item $engine "$out\ProjectVice.exe" -Force; & "$PSScriptRoot\ikona-exe.ps1" -Exe "$out\ProjectVice.exe" -Ico "$PSScriptRoot\ProjectVice.ico"
Copy-Item $new "$out\ProjectVice-Launcher.exe" -Force
foreach ($f in 'vodka.exe', 'vodka-launcher.exe', 'vodka-znver5.exe', 'vodka-portable.txt') { if (Test-Path "$out\$f") { Move-Item "$out\$f" "$old\$f" } }
if (-not (Test-Path "$out\projectvice-portable.txt")) { New-Item -ItemType File "$out\projectvice-portable.txt" | Out-Null }
$c = "$out\launcher-config.json"; $t = [IO.File]::ReadAllText($c).Replace('VODKA-RDNA\\vodka.exe', 'VODKA-RDNA\\ProjectVice.exe'); $j = $t | ConvertFrom-Json; if (-not (Test-Path $j.paths.larpExe)) { throw "core path: $($j.paths.larpExe)" }
[IO.File]::WriteAllText($c, $t, (New-Object Text.UTF8Encoding $false))
# the switch tool must notice the new program names too
$s = "$out\vodka-rdna-fix\switch.ps1"; $t = [IO.File]::ReadAllText($s); if ($t -notmatch "'ProjectVice-Launcher'") { [IO.File]::WriteAllText($s, $t.Replace("'vodka-launcher', 'vodka', 'vodka-znver5'", "'ProjectVice-Launcher', 'ProjectVice', 'vodka-launcher', 'vodka', 'vodka-znver5'")) }
Get-ChildItem $out -File | Where-Object Extension -in '.exe', '.json', '.txt' | Select-Object Name, Length | Format-Table -AutoSize
