# Installs the built setup silently in a test folder and checks it: whole, update keeps the player's files, foreign folders refused, uninstall.
param([string]$Rel = (Resolve-Path "$PSScriptRoot\..\..\..\Wydanie").Path)
$setup = "$Rel\ProjectVice-setup.exe"; $t = "$env:TEMP\pv-test-$([guid]::NewGuid().ToString('N').Substring(0,6))"; New-Item -ItemType Directory $t | Out-Null
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\ProjectVice'; if (Test-Path $key) { throw "installed here: $((Get-ItemProperty $key).InstallLocation)" }
function Run($exe, $line) { (Start-Process -FilePath $exe -ArgumentList $line -Wait -PassThru).ExitCode }
function Gone { $n = 0; while ((Test-Path $key) -and $n++ -lt 40) { Start-Sleep -Milliseconds 300 }; Start-Sleep 3 }
function Test-Tree($src, $dst) { $n = 0; $bad = 0; foreach ($f in Get-ChildItem $src -Recurse -File) { $n++; $o = $dst + $f.FullName.Substring($src.Length); if (-not (Test-Path -LiteralPath $o) -or (Get-FileHash -LiteralPath $o).Hash -ne (Get-FileHash -LiteralPath $f.FullName).Hash) { $bad++ } }; "plikow $n, roznych $bad" }
$src = "$Rel\ProjectVice"; $d = "$t\Zainstalowany tu"; $in = '/S "/D=' + $d + '" /NOSHORTCUTS'
Expand-Archive (Get-ChildItem "$Rel\ProjectVice-*.zip" | Where-Object Name -notmatch 'source').FullName "$t\zip"; "0 ZIP: $(Test-Tree $src "$t\zip\ProjectVice")"
$x = Run $setup $in; "1 instalacja: kod $x, $(Test-Tree $src $d), wpis w Windows: $((Get-ItemProperty $key).DisplayVersion)"; "  silnik: $((& "$d\ProjectVice.exe" --version | Select-Object -Last 1))"
New-Item -ItemType Directory -Force "$d\data\X", "$d\cache\a", "$d\shader-replace" | Out-Null; 'zapis' | Set-Content "$d\data\X\s.bin"; 'c' | Set-Content "$d\cache\a\c.bin"; 'moje' | Set-Content "$d\launcher-config.json"
$x = Run $setup $in; "2 aktualizacja: kod $x, zapis: $(Get-Content "$d\data\X\s.bin"), ustawienia: $(Get-Content "$d\launcher-config.json")"
New-Item -ItemType Directory "$t\obcy" | Out-Null; 'a' | Set-Content "$t\obcy\wazne.txt"; $x = Run $setup ('/S "/D=' + "$t\obcy" + '" /NOSHORTCUTS'); "3 folder z innymi plikami: kod $x, w srodku: $((Get-ChildItem "$t\obcy").Name -join ',')"
[void](Run "$d\Uninstall.exe" '/S'); Gone; "4 odinstalowanie: wpis $(Test-Path $key), zostalo: $((Get-ChildItem $d -Recurse -File | ForEach-Object { $_.FullName.Substring($d.Length) }) -join ', ')"
$x = Run $setup $in; [void](Run "$d\Uninstall.exe" '/S /ALL'); Gone; "5 z zapisami: kod $x, folder zostal: $(Test-Path $d)"
Remove-Item -Recurse -Force $t
