# The release: ..\..\..\Wydanie with the ZIP, the installer, the source (GPL) and checksums. Only listed files go in: no game data, saves, cache, settings or logs.
param([string]$Cel = '')
$ErrorActionPreference = 'Stop'; Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
$me = $PSScriptRoot; $pv = Split-Path -Parent $me; $src = Split-Path -Parent $pv; $top = Split-Path -Parent $src; $inst = "$top\projectvicegractu"; $z = "$top\pakiet-dll"
$v = '0.3.1'; $rel = if ($Cel) { $Cel } else { "$top\Wydanie" }; $out = "$rel\ProjectVice"
foreach ($x in $out, "$rel\ProjectVice-$v.zip", "$rel\ProjectVice-$v-source.zip", "$rel\ProjectVice-setup.exe", "$rel\SHA256.txt") { if (Test-Path $x) { Remove-Item -Recurse -Force $x } }
New-Item -ItemType Directory -Force "$out\licenses", "$out\scripts" | Out-Null
Copy-Item "$src\target-wydanie\release\vodka.exe" "$out\ProjectVice.exe"; Copy-Item "$src\launcher\src-tauri\target-wydanie\release\larp-launcher.exe" "$out\ProjectVice-Launcher.exe"
& "$pv\ikona-exe.ps1" -Exe "$out\ProjectVice.exe" -Ico "$pv\ProjectVice.ico" | Out-Null
foreach ($d in 'D3D12', 'fsr') { Copy-Item -Recurse "$inst\$d" "$out\$d" }
Copy-Item "$inst\SDL3.dll", "$inst\sdl3-license.txt", "$src\LICENSE" $out; Copy-Item "$z\msvcp140.dll", "$z\vcruntime140.dll", "$z\vcruntime140_1.dll" $out
Copy-Item "$inst\licenses\*" "$out\licenses"; Copy-Item "$pv\instalator\OFL.txt" "$out\licenses\Archivo-OFL.txt"; Remove-Item "$out\licenses\vodka-rdna-README.md", "$out\licenses\VI-Ultrawide-CREDITS.txt" -ErrorAction SilentlyContinue
Copy-Item "$src\scripts\get-runtimes.ps1", "$src\scripts\shader-pack.sha256" "$out\scripts"; New-Item -ItemType File "$out\projectvice-portable.txt" | Out-Null
# VODKA 0.8.1's replacement shaders: only the files its manifest lists, each with the listed hash; their sources are in shaders\vodka-0.8.1
New-Item -ItemType Directory "$out\shader-replace" | Out-Null; $m = Get-Content "$inst\shader-pack-manifest.json" -Raw | ConvertFrom-Json; if ($m.tag -ne 'v0.8.1') { throw "shader pack $($m.tag): its sources are not here" }
foreach ($f in $m.files.PSObject.Properties) { $p = "$inst\shader-replace\$($f.Name)"; if ((Get-FileHash $p).Hash -ne $f.Value) { throw "shader pack: $($f.Name)" }; if ($f.Name -like '*.dxil' -and -not (Test-Path "$src\shaders\vodka-0.8.1\$($f.Name -replace 'dxil$', 'hlsl')")) { throw "no source: $($f.Name)" }; Copy-Item $p "$out\shader-replace" }
Copy-Item "$inst\shader-pack-manifest.json" $out
function Pack($from, $zip, $prefix, $skip) { $a = [IO.Compression.ZipFile]::Open($zip, 'Create'); try { foreach ($f in [IO.Directory]::EnumerateFiles($from, '*', 'AllDirectories')) { $r = $f.Substring($from.Length + 1).Replace('\', '/'); if ($skip -and "/$r" -match $skip) { continue }; [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($a, $f, "$prefix/$r", 'Optimal') } } finally { $a.Dispose() } }
# nothing personal and nothing of the game in what goes out
$me2 = [regex]::Escape($env:USERNAME) + '|norfi' + 'czek'
function Personal($files) { foreach ($f in $files) { $b = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes($f)); if ($b -match "(?i)$me2" -or $b.Replace("`0", '') -match "(?i)$me2") { $f } } }
$bad = @(Personal ([IO.Directory]::EnumerateFiles($out, '*', 'AllDirectories'))); if ($bad) { throw "personal data in: $($bad -join ', ')" }
$game = @([IO.Directory]::EnumerateFiles($out, '*', 'AllDirectories') | Where-Object { $_ -match 'larp-image|\\(data|cache|logs|webview)\\|launcher-config' }); if ($game) { throw "game data or settings: $($game -join ', ')" }
Pack $out "$rel\ProjectVice-$v.zip" 'ProjectVice' $null
$s = Join-Path $env:TEMP ('pv-src-' + [guid]::NewGuid().ToString('N')); robocopy $src $s /E /XD target target-wydanie target-podglad target-test target-szybki node_modules .pnpm-store dist .git podglad podglad-obsidian podglad-ember podglad-0.1.0 w-toku bin .github .claude /XF .portwatch *.log *.log.f *.png /NFL /NDL /NJH /NJS /NP | Out-Null; if ($LASTEXITCODE -ge 8) { throw "robocopy $LASTEXITCODE" }
# once-only scripts that wrote parts of the source long ago: nothing uses them, they stay on this PC
Remove-Item -Recurse -Force "$s\projectvice\*.mjs", "$s\projectvice\strony.ps1", "$s\projectvice\zdjecia.ps1", "$s\projectvice\podglad-nowy" -ErrorAction SilentlyContinue
foreach ($keep in @('launcher\src-tauri\icons\icon.png', 'projectvice\logo.png', 'projectvice\baner.png') + @(Get-ChildItem "$src\launcher\public\f9\*.png" | ForEach-Object { "launcher\public\f9\$($_.Name)" })) { if (Test-Path "$src\$keep") { New-Item -ItemType Directory -Force (Split-Path "$s\$keep") | Out-Null; Copy-Item "$src\$keep" "$s\$keep" } }
$bad = @(Personal ([IO.Directory]::EnumerateFiles($s, '*', 'AllDirectories') | Where-Object { (Get-Item -LiteralPath $_).Length -lt 20MB })); if ($bad) { "source, personal data in: $($bad -join ', ')"; throw 'source' }
Pack $s "$rel\ProjectVice-$v-source.zip" "ProjectVice-$v-source" $null
# the same tree, ready for a repository
$gh = "$rel\github"; robocopy $s $gh /MIR /XD "$gh\.git" /NFL /NDL /NJH /NJS /NP | Out-Null; if ($LASTEXITCODE -ge 8) { throw "robocopy github $LASTEXITCODE" }; Remove-Item -Recurse -Force $s
# the installer: Uninstall.exe goes inside it
$net = 'C:\Windows\Microsoft.NET\Framework64\v4.0.30319'; $bin = "$pv\instalator\bin"; New-Item -ItemType Directory -Force $bin | Out-Null
$refs = 'System.dll', 'System.Core.dll', 'System.Xaml.dll', 'System.Drawing.dll', 'System.Windows.Forms.dll', 'System.Management.dll', 'System.IO.Compression.dll', 'WPF\WindowsBase.dll', 'WPF\PresentationCore.dll', 'WPF\PresentationFramework.dll' | ForEach-Object { "/r:$net\$_" }
$fonts = Get-ChildItem "$pv\instalator\*.ttf" | ForEach-Object { "/resource:$($_.FullName),$($_.Name)" }
$common = @('/nologo', '/target:winexe', '/platform:x64', '/optimize+', '/codepage:65001', "/win32icon:$pv\ProjectVice.ico", "/win32manifest:$pv\instalator\setup.manifest") + $refs + $fonts
& "$net\csc.exe" @common '/define:UNINSTALLER' "/out:$bin\Uninstall.exe" "$pv\instalator\Instalator.cs"; if ($LASTEXITCODE) { throw 'csc: Uninstall' }
& "$net\csc.exe" @common "/out:$rel\ProjectVice-setup.exe" "/resource:$rel\ProjectVice-$v.zip,payload.zip" "/resource:$bin\Uninstall.exe,uninstall.exe" "/resource:$src\LICENSE,license.txt" "$pv\instalator\Instalator.cs"; if ($LASTEXITCODE) { throw 'csc: setup' }
[IO.File]::WriteAllLines("$rel\SHA256.txt", @(Get-ChildItem $rel -File | Where-Object Extension -in '.zip', '.exe' | ForEach-Object { "$((Get-FileHash $_.FullName).Hash.ToLower())  $($_.Name)" }))
Get-ChildItem $rel -File | ForEach-Object { '{0}  {1:N1} MB' -f $_.Name, ($_.Length / 1MB) }
