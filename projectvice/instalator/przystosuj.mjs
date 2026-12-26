// ProjectVice 1.0.1's installer (Instalator.cs) for this version's files: programs in the top folder, a launcher that is a program. Run once.
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
const f = join(import.meta.dirname, 'Instalator.cs'); let t = readFileSync(f, 'utf8').replaceAll('\r\n', '\n')
const once = (a, b, n = 1) => { const c = t.split(a).length - 1; if (c !== n) throw new Error(`${c} places for: ${a.slice(0, 90)}`); t = t.replaceAll(a, () => b) }
const cut = (a, b, put) => { const i = t.indexOf(a), j = t.indexOf(b, i); if (i < 0 || j < 0) throw new Error('no block ' + a); t = t.slice(0, i) + put + t.slice(j) }
once('"1.0.1.0"', '"1.5.0.2"', 2); once('Version = "1.0.1"', 'Version = "1.5.0-pre.2"'); once('@"app\\installed.txt"', '"installed.txt"')
cut('    // ProjectVice\'s own programs running from', '    public static void Shortcut', `    public const string LauncherExe = "ProjectVice-Launcher.exe";
    // ProjectVice's own programs running from \`dir\`: the game or the launcher
    public static bool Running(string dir)
    {
        foreach (string name in new[] { "ProjectVice", "ProjectVice-Launcher" })
            foreach (var p in Process.GetProcessesByName(name))
                try { if (string.Equals(p.MainModule.FileName, Path.Combine(dir, name + ".exe"), StringComparison.OrdinalIgnoreCase)) return true; } catch { }
        return false;
    }

`)
once('set("TargetPath", PowerShell); set("Arguments", LauncherArgs(dir)); set("WorkingDirectory", dir);', 'set("TargetPath", Path.Combine(dir, LauncherExe)); set("WorkingDirectory", dir);')
once('Path.Combine(dir, @"app\\ProjectVice.ico") + ",0"); set("WindowStyle", 7);', 'Path.Combine(dir, LauncherExe) + ",0"); set("WindowStyle", 1);')
cut('    public static string PowerShell {', '    public static string DesktopLink', '')
once('File.Exists(Path.Combine(d, @"app\\ProjectVice.exe"))', 'File.Exists(Path.Combine(d, Program.LauncherExe))'); once('!File.Exists(Path.Combine(full, @"app\\ProjectVice.exe"))', '!File.Exists(Path.Combine(full, Program.LauncherExe))')
once('new[] { "zapisy", "ustawienia", "cache", "logs" }', 'Program.Own')
once('    public const string LauncherExe =', '    // what the player and the launcher make in the folder; never in the package, so an update leaves it alone\n    public static readonly string[] Own = { "data", "cache", "logs", "webview", "shader-replace", "launcher-config.json", "launcher-window.json", "bindings.ini", ".vodka-install.lock" };\n    public const string LauncherExe =')
once("                    // the player's own settings stay on an update\n                    if (there && name.StartsWith(\"ustawienia\\\\\", StringComparison.OrdinalIgnoreCase)) { files.Add(name); done += e.Length; continue; }\n", '')
once('before.Concat(new[] { "uninstall.ps1", @"app\\motion.hlsl" }).Except(files', 'before.Except(files')
once('            if (!old.StartsWith("ustawienia\\\\", StringComparison.OrdinalIgnoreCase)) try { File.Delete(Path.Combine(dir, old)); } catch { }', '            if (old.Length > 0) try { File.Delete(Path.Combine(dir, old)); } catch { }')
once('k.SetValue("DisplayIcon", Path.Combine(dir, @"app\\ProjectVice.ico"))', 'k.SetValue("DisplayIcon", Path.Combine(dir, Program.LauncherExe))')
once('new List<string> { "cache", "logs", @"app\\dlss", @"app\\streamline", @"app\\fsr", @"app\\D3D12" }', 'new List<string> { "cache", "logs", "webview", "shader-replace", "dlss", "streamline", "fsr", "xess", "D3D12" }')
once('own.AddRange(new[] { "zapisy", "ustawienia" });', 'own.Add("data");')
once('            if (keep && f.StartsWith("ustawienia\\\\", StringComparison.OrdinalIgnoreCase)) continue;\n', '')
once('foreach (string f in new[] { @"app\\SDL3.dll", @"app\\sdl3-license.txt" }) try', 'foreach (string f in keep ? new[] { ".vodka-install.lock" } : new[] { ".vodka-install.lock", "launcher-config.json", "launcher-window.json", "bindings.ini" }) try')
once('Process.Start(new ProcessStartInfo(Program.PowerShell, Program.LauncherArgs(dir)) { WorkingDirectory = dir, UseShellExecute = false, CreateNoWindow = true });', 'Process.Start(new ProcessStartInfo(Path.Combine(dir, Program.LauncherExe)) { WorkingDirectory = dir, UseShellExecute = false });')
once('Path.Combine(from, "zapisy")', 'Path.Combine(from, "data")', 2)
once('Installer.Need() / 1e9 + 5', 'Installer.Need() / 1e9 + 12')
t = t.replace('is written to app\\installed.txt', 'is written to installed.txt')
for (const bad of ['app\\', 'launcher.ps1', '"zapisy"', 'ustawienia\\', 'LauncherArgs']) if (t.includes(bad)) throw new Error('left: ' + bad)
writeFileSync(f, t); console.log('installer adapted')
