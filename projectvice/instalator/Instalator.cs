// ProjectVice's installer and uninstaller (WPF, .NET Framework 4.8, C# 5; built by zbuduj-release.ps1 with Windows' own csc).
//   ProjectVice-setup.exe    the wizard, with the release ZIP ("payload.zip"), Uninstall.exe, the license and the typeface inside
//   Uninstall.exe   the same source with UNINSTALLER defined; listed under Settings > Apps
// Per user, no administrator rights. What was installed is written to installed.txt: only that is ever removed.
// Silent: ProjectVice-setup.exe /S [/D=<folder>] [/NOSHORTCUTS]     Uninstall.exe /S [/ALL] (/ALL: saves and settings too)
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Markup;
using System.Windows.Media;
using System.Windows.Media.Animation;
using Microsoft.Win32;

[assembly: AssemblyProduct("ProjectVice")]
[assembly: AssemblyCompany("zariusz")]
[assembly: AssemblyCopyright("GPL-3.0")]
[assembly: AssemblyVersion("0.1.0.0")]
[assembly: AssemblyFileVersion("0.1.0.0")]
#if UNINSTALLER
[assembly: AssemblyTitle("ProjectVice Uninstall")]
#else
[assembly: AssemblyTitle("ProjectVice Setup")]
#endif

static class Program
{
    public const string Version = "0.1.0";
    public const string Key = @"Software\Microsoft\Windows\CurrentVersion\Uninstall\ProjectVice";
    public const string Manifest = "installed.txt";

    [STAThread]
    static int Main(string[] args)
    {
        Func<string, bool> has = a => args.Any(x => x.Equals(a, StringComparison.OrdinalIgnoreCase));
        Func<string, string> value = a => args.Where(x => x.StartsWith(a, StringComparison.OrdinalIgnoreCase)).Select(x => x.Substring(a.Length).Trim('"')).FirstOrDefault();
        try
        {
#if UNINSTALLER
            string self = Assembly.GetExecutingAssembly().Location, dir = value("/FROM=");
            if (dir == null)
            {
                // a running program cannot delete itself: go on from a copy in the temporary folder
                dir = Path.GetDirectoryName(self);
                string copy = Path.Combine(Path.GetTempPath(), "ProjectVice-Uninstall-" + Guid.NewGuid().ToString("N") + ".exe");
                File.Copy(self, copy);
                Process.Start(new ProcessStartInfo(copy, "\"/FROM=" + dir + "\" /PID=" + Process.GetCurrentProcess().Id + (has("/S") ? " /S" : "") + (has("/ALL") ? " /ALL" : "")) { UseShellExecute = false, WorkingDirectory = Path.GetTempPath() });
                return 0;
            }
            try { Process.GetProcessById(int.Parse(value("/PID=") ?? "0")).WaitForExit(10000); } catch { }
            try
            {
                if (has("/S")) new Remover(dir).Run(!has("/ALL"), null); else new Application().Run(new Wizard(dir).Window);
            }
            finally
            {
                // and this copy goes once it has ended
                Process.Start(new ProcessStartInfo("cmd.exe", "/c ping -n 3 127.0.0.1 >nul & del /f /q \"" + self + "\"") { UseShellExecute = false, CreateNoWindow = true, WorkingDirectory = Path.GetTempPath() });
            }
#else
            if (has("/S")) { new Installer(value("/D=") ?? Installer.DefaultDir(), !has("/NOSHORTCUTS"), !has("/NOSHORTCUTS")).Run(null); return 0; }
            new Application().Run(new Wizard(null).Window);
#endif
            return 0;
        }
        catch (Exception e)
        {
            if (has("/S")) { Console.Error.WriteLine(e.Message); return 1; }
            MessageBox.Show(e.Message, "ProjectVice", MessageBoxButton.OK, MessageBoxImage.Error);
            return 1;
        }
    }

    public static Stream Resource(string name) { return Assembly.GetExecutingAssembly().GetManifestResourceStream(name); }

    // what the player and the launcher make in the folder; never in the package, so an update leaves it alone
    public static readonly string[] Own = { "data", "cache", "logs", "webview", "shader-replace", "launcher-config.json", "launcher-window.json", "bindings.ini", ".vodka-install.lock" };
    public const string LauncherExe = "ProjectVice-Launcher.exe";
    // ProjectVice's own programs running from `dir`: the game or the launcher
    public static bool Running(string dir)
    {
        foreach (string name in new[] { "ProjectVice", "ProjectVice-Launcher" })
            foreach (var p in Process.GetProcessesByName(name))
                try { if (string.Equals(p.MainModule.FileName, Path.Combine(dir, name + ".exe"), StringComparison.OrdinalIgnoreCase)) return true; } catch { }
        return false;
    }

    public static void Shortcut(string path, string dir)
    {
        var type = Type.GetTypeFromProgID("WScript.Shell"); object shell = Activator.CreateInstance(type);
        object l = type.InvokeMember("CreateShortcut", BindingFlags.InvokeMethod, null, shell, new object[] { path });
        Action<string, object> set = (n, v) => l.GetType().InvokeMember(n, BindingFlags.SetProperty, null, l, new[] { v });
        set("TargetPath", Path.Combine(dir, LauncherExe)); set("WorkingDirectory", dir);
        set("IconLocation", Path.Combine(dir, LauncherExe) + ",0"); set("WindowStyle", 1); set("Description", "ProjectVice");
        l.GetType().InvokeMember("Save", BindingFlags.InvokeMethod, null, l, null);
    }
    public static string DesktopLink { get { return Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory), "ProjectVice.lnk"); } }
    public static string StartLink { get { return Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Programs), "ProjectVice.lnk"); } }
}

#if !UNINSTALLER
class Installer
{
    readonly string dir; readonly bool desktop, start;
    public volatile bool Cancel;
    public Installer(string dir, bool desktop, bool start) { this.dir = Path.GetFullPath(dir.Trim()).TrimEnd('\\'); this.desktop = desktop; this.start = start; }

    public static string Installed(out string version)
    {
        version = null;
        using (var k = Registry.CurrentUser.OpenSubKey(Program.Key))
        {
            if (k == null) return null;
            string d = k.GetValue("InstallLocation") as string; version = k.GetValue("DisplayVersion") as string;
            return d != null && File.Exists(Path.Combine(d, Program.LauncherExe)) ? d : null;
        }
    }
    public static string DefaultDir() { string v; return Installed(out v) ?? @"C:\Games\ProjectVice"; }

    // Why this folder will not do, or null. A folder with other things in it is left alone.
    public static string Problem(string path, out string better)
    {
        better = null;
        string full;
        try { if (!Path.IsPathRooted(path) || path.Length < 4) return "path"; full = Path.GetFullPath(path).TrimEnd('\\'); } catch { return "path"; }
        string win = Environment.GetFolderPath(Environment.SpecialFolder.Windows), pf = Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles), pf86 = Environment.GetFolderPath(Environment.SpecialFolder.ProgramFilesX86);
        foreach (string no in new[] { win, pf, pf86 }) if (full.StartsWith(no, StringComparison.OrdinalIgnoreCase)) return "protected";
        if (File.Exists(full)) return "path";
        if (Directory.Exists(full) && !File.Exists(Path.Combine(full, Program.LauncherExe))
            && Directory.EnumerateFileSystemEntries(full).Any(e => !Program.Own.Contains(Path.GetFileName(e), StringComparer.OrdinalIgnoreCase)))
        {
            better = Path.Combine(full, "ProjectVice"); return "other";
        }
        return null;
    }

    static long need = -1;
    public static long Need() // the unpacked files, in bytes
    {
        if (need < 0) using (var z = new ZipArchive(Program.Resource("payload.zip"), ZipArchiveMode.Read)) need = z.Entries.Sum(e => e.Length);
        return need;
    }

    static string Inside(ZipArchiveEntry e) // the ZIP has one folder "ProjectVice" on top
    {
        string n = e.FullName.Replace('/', '\\'); int c = n.IndexOf('\\');
        return c < 0 ? "" : n.Substring(c + 1);
    }

    public void Run(Action<double, string> report)
    {
        string better, why = Problem(dir, out better);
        if (why != null) throw new InvalidOperationException(why == "other" ? "This folder holds other files: " + dir : "Not a usable folder: " + dir);
        if (Program.Running(dir)) throw new InvalidOperationException("ProjectVice is running. Close it and try again.");
        var made = new List<string>(); var madeDirs = new List<string>(); var files = new List<string>();
        string list = Path.Combine(dir, Program.Manifest);
        string[] before = File.Exists(list) ? File.ReadAllLines(list) : new string[0];
        try
        {
            MakeDir(dir, madeDirs);
            using (var zip = new ZipArchive(Program.Resource("payload.zip"), ZipArchiveMode.Read))
            {
                long done = 0, all = Math.Max(1, Need()); var buffer = new byte[1 << 20];
                foreach (var e in zip.Entries)
                {
                    string name = Inside(e); if (name.Length == 0 || name.EndsWith("\\")) continue;
                    string target = Path.GetFullPath(Path.Combine(dir, name));
                    if (!target.StartsWith(dir + "\\", StringComparison.OrdinalIgnoreCase)) throw new InvalidDataException("A file outside the folder: " + name);
                    MakeDir(Path.GetDirectoryName(target), madeDirs);
                    bool there = File.Exists(target);
                    string part = target + ".new";
                    try
                    {
                        using (var from = e.Open()) using (var to = File.Create(part))
                        {
                            int n; while ((n = from.Read(buffer, 0, buffer.Length)) > 0)
                            {
                                if (Cancel) throw new OperationCanceledException();
                                to.Write(buffer, 0, n); done += n;
                                if (report != null) report(0.96 * done / all, name);
                            }
                        }
                        if (new FileInfo(part).Length != e.Length) throw new InvalidDataException("Not written whole: " + name);
                        if (there) { File.SetAttributes(target, FileAttributes.Normal); File.Delete(target); } else made.Add(target);
                        File.Move(part, target);
                    }
                    finally { if (File.Exists(part)) File.Delete(part); }
                    files.Add(name);
                }
            }
            string un = Path.Combine(dir, "Uninstall.exe");
            if (!File.Exists(un)) made.Add(un);
            using (var from = Program.Resource("uninstall.exe")) using (var to = File.Create(un)) from.CopyTo(to);
            files.Add("Uninstall.exe"); files.Add(Program.Manifest);
            File.WriteAllLines(list, files, Encoding.UTF8);
        }
        catch
        {
            // leave nothing behind of an install that did not finish
            foreach (string f in made) try { File.Delete(f); } catch { }
            madeDirs.Reverse(); foreach (string d in madeDirs) try { Directory.Delete(d); } catch { }
            throw;
        }
        // what an older version had and this one has not
        foreach (string old in before.Except(files, StringComparer.OrdinalIgnoreCase))
            if (old.Length > 0) try { File.Delete(Path.Combine(dir, old)); } catch { }
        if (report != null) report(0.98, "Windows");
        if (desktop) Program.Shortcut(Program.DesktopLink, dir);
        if (start) Program.Shortcut(Program.StartLink, dir);
        using (var k = Registry.CurrentUser.CreateSubKey(Program.Key))
        {
            string u = "\"" + Path.Combine(dir, "Uninstall.exe") + "\"";
            k.SetValue("DisplayName", "ProjectVice"); k.SetValue("DisplayVersion", Program.Version); k.SetValue("Publisher", "zariusz");
            k.SetValue("DisplayIcon", Path.Combine(dir, Program.LauncherExe)); k.SetValue("InstallLocation", dir);
            k.SetValue("UninstallString", u); k.SetValue("QuietUninstallString", u + " /S");
            k.SetValue("InstallDate", DateTime.Now.ToString("yyyyMMdd"));
            k.SetValue("NoModify", 1, RegistryValueKind.DWord); k.SetValue("NoRepair", 1, RegistryValueKind.DWord);
            k.SetValue("EstimatedSize", (int)(Need() / 1024), RegistryValueKind.DWord);
        }
        if (report != null) report(1, "");
    }

    static void MakeDir(string d, List<string> made)
    {
        if (Directory.Exists(d)) return;
        string up = Path.GetDirectoryName(d); if (up != null) MakeDir(up, made);
        Directory.CreateDirectory(d); made.Add(d);
    }
}
#else
class Remover
{
    readonly string dir;
    public Remover(string dir) { this.dir = Path.GetFullPath(dir).TrimEnd('\\'); }
    public void Run(bool keep, Action<double, string> report)
    {
        string list = Path.Combine(dir, Program.Manifest);
        if (!File.Exists(list)) throw new FileNotFoundException("ProjectVice is not installed in " + dir);
        if (Program.Running(dir)) throw new InvalidOperationException("ProjectVice is running. Close it and try again.");
        var files = File.ReadAllLines(list).Where(f => f.Length > 0).ToList();
        var dirs = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        // made by ProjectVice itself while it was used
        var own = new List<string> { "cache", "logs", "webview", "shader-replace", "dlss", "streamline", "fsr", "xess", "D3D12" };
        if (!keep) own.Add("data");
        int i = 0;
        foreach (string f in files)
        {
            if (report != null) report(0.5 * ++i / files.Count, f);
            string p = Path.GetFullPath(Path.Combine(dir, f)); if (!p.StartsWith(dir + "\\", StringComparison.OrdinalIgnoreCase)) continue;
            for (string d = Path.GetDirectoryName(p); d.Length > dir.Length; d = Path.GetDirectoryName(d)) dirs.Add(d);
            try { if (File.Exists(p)) { File.SetAttributes(p, FileAttributes.Normal); File.Delete(p); } } catch { }
        }
        foreach (string o in own)
        {
            if (report != null) report(0.5 + 0.45 * own.IndexOf(o) / own.Count, o);
            try { string p = Path.Combine(dir, o); if (Directory.Exists(p)) Directory.Delete(p, true); } catch { }
        }
        foreach (string f in keep ? new[] { ".vodka-install.lock" } : new[] { ".vodka-install.lock", "launcher-config.json", "launcher-window.json", "bindings.ini" }) try { File.Delete(Path.Combine(dir, f)); } catch { }
        // folders only when nothing of the player's is left in them
        foreach (string d in dirs.OrderByDescending(x => x.Length).Concat(new[] { dir })) try { if (Directory.Exists(d) && !Directory.EnumerateFileSystemEntries(d).Any()) Directory.Delete(d); } catch { }
        foreach (string l in new[] { Program.DesktopLink, Program.StartLink }) try { if (File.Exists(l)) File.Delete(l); } catch { }
        using (var k = Registry.CurrentUser.OpenSubKey(Program.Key))
            if (k == null || !string.Equals(k.GetValue("InstallLocation") as string, dir, StringComparison.OrdinalIgnoreCase)) { if (report != null) report(1, ""); return; }
        Registry.CurrentUser.DeleteSubKeyTree(Program.Key, false);
        if (report != null) report(1, "");
    }
}
#endif

// The window: a black frame with the steps on the left, the page on the right.
class Wizard
{
    public readonly Window Window;
    readonly string from; readonly Border page; readonly StackPanel steps; readonly Button back, next, cancel;
    int step; string lang; bool busy; Border bar; TextBlock file, percent;
    static readonly string[] Langs = { "en", "pl", "de", "ru" };
#if !UNINSTALLER
    string dir = Installer.DefaultDir(); bool desktop = true, start = true, open = true; Installer job; string oldVersion;
#else
    bool keep = true;
#endif

    static Brush B(string c) { var b = (Brush)new BrushConverter().ConvertFromString(c); b.Freeze(); return b; }
    static readonly Brush Red = B("#D91C2B"), Dim = B("#B4B4B8"), Raised = B("#262628"), Line = B("#29292B"), White = Brushes.White;

    string L(string en, string pl, string de, string ru) { return lang == "pl" ? pl : lang == "de" ? de : lang == "ru" ? ru : en; }

    public Wizard(string from)
    {
        this.from = from;
        string two = System.Globalization.CultureInfo.CurrentUICulture.TwoLetterISOLanguageName; lang = Langs.Contains(two) ? two : "en";
        Window = (Window)XamlReader.Parse(Xaml);
        Window.FontFamily = Face();
        page = (Border)Window.FindName("Page"); steps = (StackPanel)Window.FindName("Steps");
        back = (Button)Window.FindName("Back"); next = (Button)Window.FindName("Next"); cancel = (Button)Window.FindName("Cancel");
        ((UIElement)Window.FindName("Drag")).MouseLeftButtonDown += (s, e) => Window.DragMove();
        ((UIElement)Window.FindName("Side")).MouseLeftButtonDown += (s, e) => Window.DragMove();
        ((Button)Window.FindName("Close")).Click += (s, e) => Window.Close();
        ((Button)Window.FindName("Min")).Click += (s, e) => Window.WindowState = WindowState.Minimized;
        ((TextBlock)Window.FindName("Ver")).Text = "v" + Program.Version;
        cancel.Click += (s, e) => Window.Close(); back.Click += (s, e) => Go(step - 1); next.Click += (s, e) => Next();
        Window.Closing += (s, e) =>
        {
            if (!busy) return;
            e.Cancel = true;
#if !UNINSTALLER
            if (job != null && MessageBox.Show(Window, L("Stop the installation?", "Przerwać instalację?", "Installation abbrechen?", "Прервать установку?"), "ProjectVice", MessageBoxButton.YesNo, MessageBoxImage.Question) == MessageBoxResult.Yes) job.Cancel = true;
#endif
        };
        try { using (var i = System.Drawing.Icon.ExtractAssociatedIcon(Assembly.GetExecutingAssembly().Location)) Window.Icon = System.Windows.Interop.Imaging.CreateBitmapSourceFromHIcon(i.Handle, Int32Rect.Empty, null); } catch { }
#if !UNINSTALLER
        Installer.Installed(out oldVersion);
#endif
        Go(0);
    }

    // Archivo, from this program's own resources by way of the temporary folder
    static FontFamily Face()
    {
        try
        {
            string d = Path.Combine(Path.GetTempPath(), "ProjectVice-setup-fonts"); Directory.CreateDirectory(d);
            foreach (string n in Assembly.GetExecutingAssembly().GetManifestResourceNames().Where(x => x.EndsWith(".ttf")))
                try { using (var f = Program.Resource(n)) { var to = new FileInfo(Path.Combine(d, n)); if (!to.Exists || to.Length != f.Length) using (var o = to.Create()) f.CopyTo(o); } } catch { } // (not while another window uses it)
            return new FontFamily(new Uri(d + "\\"), "./#Archivo, Segoe UI");
        }
        catch { return new FontFamily("Segoe UI"); }
    }

    static TextBlock T(string s, double size, Brush c, FontWeight w)
    {
        return new TextBlock { Text = s, FontSize = size, Foreground = c, FontWeight = w, TextWrapping = TextWrapping.Wrap, LineHeight = Math.Round(size * 1.42), LineStackingStrategy = LineStackingStrategy.BlockLineHeight };
    }
    static TextBlock Body(string s) { var t = T(s, 14, Dim, FontWeights.Medium); t.Margin = new Thickness(0, 0, 0, 12); return t; }
    Button Btn(string s, Action a) { var b = new Button { Content = s, Style = (Style)Window.FindResource("Btn") }; b.Click += (x, e) => a(); return b; }
    CheckBox Check(string s, bool on, Action<bool> set)
    {
        var c = new CheckBox { Content = s, IsChecked = on, Style = (Style)Window.FindResource("Switch"), Margin = new Thickness(0, 0, 0, 10) };
        c.Click += (x, e) => set(c.IsChecked == true); return c;
    }

#if !UNINSTALLER
    string[] Names { get { return new[] { L("Welcome", "Start", "Start", "Начало"), L("License", "Licencja", "Lizenz", "Лицензия"), L("Folder", "Folder", "Ordner", "Папка"), L("Installing", "Instalacja", "Installation", "Установка"), L("Done", "Gotowe", "Fertig", "Готово") }; } }
#else
    string[] Names { get { return new[] { L("Uninstall", "Odinstaluj", "Deinstallieren", "Удаление"), L("Removing", "Usuwanie", "Entfernen", "Удаляю"), L("Done", "Gotowe", "Fertig", "Готово") }; } }
#endif

    public void Go(int to)
    {
        step = to; var names = Names; steps.Children.Clear();
        for (int i = 0; i < names.Length; i++)
        {
            var t = T(names[i], 14.5, i == step ? White : B(i < step ? "#B4B4B8" : "#6E6E74"), FontWeights.SemiBold);
            var dot = new Border { Width = 8, Height = 8, CornerRadius = new CornerRadius(4), Background = i <= step ? Red : B("#39393C"), Margin = new Thickness(0, 0, 13, 0), VerticalAlignment = VerticalAlignment.Center };
            var row = new StackPanel { Orientation = Orientation.Horizontal }; row.Children.Add(dot); row.Children.Add(t);
            steps.Children.Add(new Border { Child = row, Padding = new Thickness(14, 10, 12, 10), CornerRadius = new CornerRadius(8), Margin = new Thickness(0, 0, 0, 3), Background = i == step ? B("#1E1E20") : Brushes.Transparent });
        }
        cancel.Content = L("Cancel", "Anuluj", "Abbrechen", "Отмена"); back.Content = L("Back", "Wstecz", "Zurück", "Назад"); next.Content = L("Next", "Dalej", "Weiter", "Далее");
        back.Visibility = Visibility.Collapsed; cancel.Visibility = Visibility.Visible; next.Visibility = Visibility.Visible; next.IsEnabled = true;
        var p = Build(); page.Child = p;
        int n = 0;
        foreach (UIElement c in p.Children)
        {
            c.Opacity = 0; var move = new TranslateTransform(0, 10); c.RenderTransform = move; var at = TimeSpan.FromMilliseconds(40 * n++);
            c.BeginAnimation(UIElement.OpacityProperty, new DoubleAnimation(0, 1, TimeSpan.FromMilliseconds(220)) { BeginTime = at });
            move.BeginAnimation(TranslateTransform.YProperty, new DoubleAnimation(10, 0, TimeSpan.FromMilliseconds(260)) { BeginTime = at, EasingFunction = new CubicEase() });
        }
    }

    StackPanel Title(string s)
    {
        var p = new StackPanel(); var t = T(s, 28, White, FontWeights.ExtraBold); t.Margin = new Thickness(0, 0, 0, 14); p.Children.Add(t); return p;
    }

    void Progress(StackPanel p)
    {
        back.Visibility = Visibility.Collapsed; next.Visibility = Visibility.Collapsed;
        percent = T("0%", 40, White, FontWeights.ExtraBold); percent.Margin = new Thickness(0, 18, 0, 10); p.Children.Add(percent);
        bar = new Border { Background = Red, CornerRadius = new CornerRadius(3), Width = 0, HorizontalAlignment = HorizontalAlignment.Left };
        p.Children.Add(new Border { Background = B("#39393C"), CornerRadius = new CornerRadius(3), Height = 6, Width = 440, HorizontalAlignment = HorizontalAlignment.Left, Child = bar });
        file = T("", 12.5, Dim, FontWeights.Medium); file.Margin = new Thickness(0, 12, 0, 0); file.TextTrimming = TextTrimming.CharacterEllipsis; file.TextWrapping = TextWrapping.NoWrap; p.Children.Add(file);
    }
    DateTime shown;
    void Report(double part, string name)
    {
        if (part < 1 && (DateTime.Now - shown).TotalMilliseconds < 40) return; shown = DateTime.Now;
        Window.Dispatcher.BeginInvoke((Action)(() =>
        {
            percent.Text = Math.Floor(part * 100) + "%"; file.Text = name;
            bar.BeginAnimation(FrameworkElement.WidthProperty, new DoubleAnimation(440 * part, TimeSpan.FromMilliseconds(120)));
        }));
    }
    void Work(Action work, int after, int onError)
    {
        busy = true;
        new Thread(() =>
        {
            Exception err = null; try { work(); Thread.Sleep(250); } catch (Exception e) { err = e; }
            Window.Dispatcher.BeginInvoke((Action)(() =>
            {
                busy = false;
                if (err == null) { Go(after); return; }
                if (!(err is OperationCanceledException)) MessageBox.Show(Window, err.Message, "ProjectVice", MessageBoxButton.OK, MessageBoxImage.Error);
                Go(onError);
            }));
        }) { IsBackground = true }.Start();
    }

#if !UNINSTALLER
    [DllImport("kernel32.dll")] static extern bool IsProcessorFeaturePresent(uint feature);

    StackPanel Build()
    {
        if (step == 0)
        {
            var p = Title(oldVersion == null ? "ProjectVice " + Program.Version : L("Update ProjectVice", "Aktualizacja ProjectVice", "ProjectVice aktualisieren", "Обновление ProjectVice"));
            p.Children.Add(Body(L("Runs your own copy of the Xbox Series game on a Windows PC. No game files are included: you pick the game folder after the installation.",
                "Uruchamia twoją kopię gry z Xbox Series na komputerze z Windows. Plików gry tu nie ma: folder gry wskażesz po instalacji.",
                "Startet deine eigene Kopie des Xbox-Series-Spiels auf einem Windows-PC. Spieldateien sind nicht dabei: Den Spielordner wählst du nach der Installation.",
                "Запускает вашу копию игры для Xbox Series на ПК с Windows. Файлов игры здесь нет: папку игры вы выберете после установки.")));
            p.Children.Add(Body(L("Needs: Windows 10 or 11 (64-bit), a processor with AVX2, a DirectX 12 graphics card (AMD Radeon RX 6000 or NVIDIA GeForce RTX and newer) and 16 GB of RAM.",
                "Wymagania: Windows 10 lub 11 (64-bit), procesor z AVX2, karta graficzna DirectX 12 (AMD Radeon RX 6000 lub NVIDIA GeForce RTX i nowsze) oraz 16 GB RAM.",
                "Benötigt: Windows 10 oder 11 (64-Bit), einen Prozessor mit AVX2, eine DirectX-12-Grafikkarte (AMD Radeon RX 6000 oder NVIDIA GeForce RTX und neuer) und 16 GB RAM.",
                "Нужно: Windows 10 или 11 (64-бит), процессор с AVX2, видеокарта DirectX 12 (AMD Radeon RX 6000 или NVIDIA GeForce RTX и новее) и 16 ГБ памяти.")));
            bool avx2 = IsProcessorFeaturePresent(40);
            if (!avx2 || !Environment.Is64BitOperatingSystem)
            {
                var w = T(L("This processor has no AVX2: ProjectVice will not start on it.", "Ten procesor nie ma AVX2: ProjectVice się na nim nie uruchomi.", "Dieser Prozessor hat kein AVX2: ProjectVice startet darauf nicht.", "У этого процессора нет AVX2: ProjectVice на нём не запустится."), 14, B("#F5B93D"), FontWeights.SemiBold);
                w.Margin = new Thickness(0, 0, 0, 12); p.Children.Add(w);
            }
            if (oldVersion != null) p.Children.Add(Body(L("Installed now: {0}. Your saves and settings stay.", "Teraz zainstalowana: {0}. Zapisy i ustawienia zostaną.", "Derzeit installiert: {0}. Spielstände und Einstellungen bleiben.", "Сейчас установлена: {0}. Сохранения и настройки останутся.").Replace("{0}", oldVersion)));
            var seg = new StackPanel { Orientation = Orientation.Horizontal };
            string[] names = { "English", "Polski", "Deutsch", "Русский" };
            for (int i = 0; i < 4; i++)
            {
                string l = Langs[i]; var r = new RadioButton { Content = names[i], IsChecked = l == lang, Style = (Style)Window.FindResource("Seg"), GroupName = "lang" };
                r.Click += (s, e) => { lang = l; Go(0); }; seg.Children.Add(r);
            }
            p.Children.Add(new Border { Background = Brushes.Black, CornerRadius = new CornerRadius(8), Padding = new Thickness(3), HorizontalAlignment = HorizontalAlignment.Left, Margin = new Thickness(0, 6, 0, 0), Child = seg });
            return p;
        }
        if (step == 1)
        {
            back.Visibility = Visibility.Visible;
            var p = Title(L("Free software, GPL-3.0", "Wolne oprogramowanie, GPL-3.0", "Freie Software, GPL-3.0", "Свободная программа, GPL-3.0"));
            p.Children.Add(Body(L("You may use, share and change ProjectVice under this license. It comes with no warranty.", "Możesz używać ProjectVice, udostępniać go i zmieniać na zasadach tej licencji. Nie ma na niego gwarancji.", "Du darfst ProjectVice unter dieser Lizenz nutzen, weitergeben und ändern. Es gibt keine Gewährleistung.", "ProjectVice можно использовать, распространять и изменять по этой лицензии. Гарантий нет.")));
            string text; using (var r = new StreamReader(Program.Resource("license.txt"))) text = r.ReadToEnd();
            p.Children.Add(new TextBox { Text = text, IsReadOnly = true, Height = 212, FontFamily = new FontFamily("Consolas"), FontSize = 10.5, Background = Brushes.Black, Foreground = Dim, BorderThickness = new Thickness(0), Padding = new Thickness(10), VerticalScrollBarVisibility = ScrollBarVisibility.Auto });
            return p;
        }
        if (step == 2)
        {
            back.Visibility = Visibility.Visible; next.Content = oldVersion == null ? L("Install", "Instaluj", "Installieren", "Установить") : L("Update", "Aktualizuj", "Aktualisieren", "Обновить");
            var p = Title(L("Where to install", "Gdzie zainstalować", "Wohin installieren", "Куда установить"));
            p.Children.Add(Body(L("Prepared shaders and saves are kept in this folder too.", "W tym folderze będą też przygotowane shadery i zapisy.", "In diesem Ordner liegen später auch die vorbereiteten Shader und Spielstände.", "В этой папке будут и подготовленные шейдеры, и сохранения.")));
            var info = T("", 13, Dim, FontWeights.Medium); info.Margin = new Thickness(0, 10, 0, 20);
            var box = new TextBox { Text = dir, Width = 330, Height = 38, FontSize = 14, Background = Brushes.Black, Foreground = White, CaretBrush = White, BorderThickness = new Thickness(0), Padding = new Thickness(10, 8, 10, 0) };
            Action test = () =>
            {
                string better, why = Installer.Problem(dir, out better); long free = -1;
                try { free = new DriveInfo(Path.GetPathRoot(Path.GetFullPath(dir))).AvailableFreeSpace; } catch { if (why == null) why = "path"; }
                double needGb = Installer.Need() / 1e9 + 12;
                info.Foreground = why == null && free > needGb * 1e9 ? Dim : B("#F5B93D"); next.IsEnabled = why == null && free > Installer.Need() * 1.1;
                info.Text = why == "other" ? L("This folder holds other files. Add a folder of its own, for example ", "W tym folderze są inne pliki. Dodaj osobny folder, na przykład ", "In diesem Ordner liegen andere Dateien. Nimm einen eigenen, zum Beispiel ", "В этой папке есть другие файлы. Укажите отдельную, например ") + better
                    : why == "protected" ? L("Windows protects this folder. Pick another one.", "Windows chroni ten folder. Wybierz inny.", "Windows schützt diesen Ordner. Wähle einen anderen.", "Windows защищает эту папку. Выберите другую.")
                    : why != null ? L("Type a full folder path.", "Wpisz pełną ścieżkę folderu.", "Gib einen vollständigen Ordnerpfad ein.", "Введите полный путь к папке.")
                    : L("Needs {0} GB with the shaders. Free: {1} GB.", "Potrzeba {0} GB razem z shaderami. Wolne: {1} GB.", "Benötigt {0} GB mit den Shadern. Frei: {1} GB.", "Нужно {0} ГБ вместе с шейдерами. Свободно: {1} ГБ.").Replace("{0}", needGb.ToString("0.0")).Replace("{1}", (free / 1e9).ToString("0"));
            };
            box.TextChanged += (s, e) => { dir = box.Text.Trim(); test(); };
            var browse = Btn(L("Browse", "Wybierz", "Durchsuchen", "Обзор"), () =>
            {
                using (var f = new System.Windows.Forms.FolderBrowserDialog())
                    if (f.ShowDialog() == System.Windows.Forms.DialogResult.OK)
                    {
                        string better; box.Text = Installer.Problem(f.SelectedPath, out better) == "other" ? better : f.SelectedPath;
                    }
            });
            browse.Height = 38; browse.Margin = new Thickness(8, 0, 0, 0);
            var row = new StackPanel { Orientation = Orientation.Horizontal }; row.Children.Add(box); row.Children.Add(browse);
            p.Children.Add(row); p.Children.Add(info);
            p.Children.Add(Check(L("Shortcut on the desktop", "Skrót na pulpicie", "Verknüpfung auf dem Desktop", "Ярлык на рабочем столе"), desktop, v => desktop = v));
            p.Children.Add(Check(L("Shortcut in the Start menu", "Skrót w menu Start", "Verknüpfung im Startmenü", "Ярлык в меню «Пуск»"), start, v => start = v));
            test(); return p;
        }
        if (step == 3)
        {
            var p = Title(L("Installing", "Instaluję", "Wird installiert", "Установка")); Progress(p);
            job = new Installer(dir, desktop, start); Work(() => job.Run(Report), 4, 2); return p;
        }
        {
            cancel.Visibility = Visibility.Collapsed; next.Content = L("Finish", "Zakończ", "Fertigstellen", "Готово");
            var p = Title(L("ProjectVice is installed", "ProjectVice jest zainstalowany", "ProjectVice ist installiert", "ProjectVice установлен"));
            p.Children.Add(Body("1. " + L("Pick the folder with your game.", "Wskaż folder ze swoją grą.", "Wähle den Ordner mit deinem Spiel.", "Выберите папку с вашей игрой.")));
            p.Children.Add(Body("2. " + L("Press Prepare shaders once. It takes 30-60 minutes; the game window closes by itself.", "Kliknij raz Przygotuj shadery. Trwa to 30-60 minut, a okno gry samo się zamknie.", "Klicke einmal auf Shader vorbereiten. Das dauert 30-60 Minuten; das Spielfenster schließt sich selbst.", "Один раз нажмите «Подготовить шейдеры». Это займёт 30-60 минут; окно игры закроется само.")));
            p.Children.Add(Body("3. " + L("Press Play.", "Kliknij Graj.", "Klicke auf Spielen.", "Нажмите «Играть».")));
            p.Children.Add(Body(L("To remove it: Windows Settings > Apps > ProjectVice.", "Odinstalowanie: Ustawienia Windows > Aplikacje > ProjectVice.", "Zum Entfernen: Windows-Einstellungen > Apps > ProjectVice.", "Удаление: Параметры Windows > Приложения > ProjectVice.")));
            p.Children.Add(Check(L("Open ProjectVice now", "Otwórz teraz ProjectVice", "ProjectVice jetzt öffnen", "Открыть ProjectVice сейчас"), open, v => open = v));
            return p;
        }
    }
    void Next()
    {
        if (step < 4) { Go(step + 1); return; }
        if (open) try { Process.Start(new ProcessStartInfo(Path.Combine(dir, Program.LauncherExe)) { WorkingDirectory = dir, UseShellExecute = false }); } catch { }
        Window.Close();
    }
#else
    StackPanel Build()
    {
        if (step == 0)
        {
            next.Content = L("Uninstall", "Odinstaluj", "Deinstallieren", "Удалить");
            var p = Title(L("Remove ProjectVice?", "Usunąć ProjectVice?", "ProjectVice entfernen?", "Удалить ProjectVice?"));
            p.Children.Add(Body(from));
            p.Children.Add(Body(L("The program, its shortcuts and the prepared shaders are removed. Your game is not touched.", "Usunięte zostaną program, skróty i przygotowane shadery. Twoja gra zostaje nietknięta.", "Das Programm, seine Verknüpfungen und die vorbereiteten Shader werden entfernt. Dein Spiel bleibt unberührt.", "Будут удалены программа, ярлыки и подготовленные шейдеры. Сама игра не затрагивается.")));
            p.Children.Add(Check(L("Keep my saves and settings", "Zostaw moje zapisy i ustawienia", "Spielstände und Einstellungen behalten", "Оставить сохранения и настройки"), keep, v => keep = v));
            return p;
        }
        if (step == 1)
        {
            var p = Title(L("Removing", "Usuwam", "Wird entfernt", "Удаляю")); cancel.Visibility = Visibility.Collapsed; Progress(p);
            bool k = keep; Work(() => new Remover(from).Run(k, Report), 2, 0); return p;
        }
        {
            cancel.Visibility = Visibility.Collapsed; next.Content = L("Close", "Zamknij", "Schließen", "Закрыть");
            var p = Title(L("ProjectVice is removed", "ProjectVice został usunięty", "ProjectVice ist entfernt", "ProjectVice удалён"));
            if (keep && Directory.Exists(Path.Combine(from, "data"))) p.Children.Add(Body(L("Your saves are still in ", "Twoje zapisy są nadal w ", "Deine Spielstände liegen noch in ", "Ваши сохранения остались в ") + Path.Combine(from, "data")));
            return p;
        }
    }
    void Next() { if (step == 2) Window.Close(); else Go(step + 1); }
#endif

    const string Xaml = @"
<Window xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml'
        Title='ProjectVice' Width='760' Height='500' ResizeMode='CanMinimize' WindowStyle='None' Background='#000000' Foreground='#FFFFFF' FontSize='14' FontWeight='Medium'
        WindowStartupLocation='CenterScreen' UseLayoutRounding='True' SnapsToDevicePixels='True'>
  <WindowChrome.WindowChrome><WindowChrome CaptionHeight='0' ResizeBorderThickness='0' GlassFrameThickness='0' CornerRadius='12'/></WindowChrome.WindowChrome>
  <Window.Resources>
    <Style x:Key='Btn' TargetType='Button'>
      <Setter Property='Background' Value='#262628'/><Setter Property='Foreground' Value='#FFFFFF'/><Setter Property='FontWeight' Value='SemiBold'/><Setter Property='Cursor' Value='Hand'/>
      <Setter Property='Height' Value='40'/><Setter Property='Padding' Value='20,0'/>
      <Setter Property='Template'><Setter.Value><ControlTemplate TargetType='Button'>
        <Border x:Name='b' Background='{TemplateBinding Background}' CornerRadius='8' Padding='{TemplateBinding Padding}'><ContentPresenter HorizontalAlignment='Center' VerticalAlignment='Center'/></Border>
        <ControlTemplate.Triggers>
          <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='b' Property='Opacity' Value='0.85'/></Trigger>
          <Trigger Property='IsEnabled' Value='False'><Setter TargetName='b' Property='Opacity' Value='0.35'/></Trigger>
        </ControlTemplate.Triggers></ControlTemplate></Setter.Value></Setter>
    </Style>
    <Style x:Key='Chrome' TargetType='Button' BasedOn='{StaticResource Btn}'><Setter Property='Background' Value='Transparent'/><Setter Property='Foreground' Value='#B4B4B8'/><Setter Property='Height' Value='32'/><Setter Property='Padding' Value='16,0'/><Setter Property='FontFamily' Value='Segoe Fluent Icons, Segoe MDL2 Assets'/><Setter Property='FontSize' Value='10'/></Style>
    <Style x:Key='Seg' TargetType='RadioButton'>
      <Setter Property='Foreground' Value='#B4B4B8'/><Setter Property='FontSize' Value='13'/><Setter Property='FontWeight' Value='SemiBold'/><Setter Property='Cursor' Value='Hand'/>
      <Setter Property='Template'><Setter.Value><ControlTemplate TargetType='RadioButton'>
        <Border x:Name='b' Background='Transparent' CornerRadius='6' Padding='12,6'><ContentPresenter/></Border>
        <ControlTemplate.Triggers><Trigger Property='IsChecked' Value='True'><Setter TargetName='b' Property='Background' Value='#D91C2B'/><Setter Property='Foreground' Value='#FFFFFF'/></Trigger></ControlTemplate.Triggers>
      </ControlTemplate></Setter.Value></Setter>
    </Style>
    <Style x:Key='Switch' TargetType='CheckBox'>
      <Setter Property='Foreground' Value='#FFFFFF'/><Setter Property='FontWeight' Value='SemiBold'/><Setter Property='Cursor' Value='Hand'/>
      <Setter Property='Template'><Setter.Value><ControlTemplate TargetType='CheckBox'>
        <StackPanel Orientation='Horizontal' Background='Transparent'>
          <Grid Width='42' Height='24' Margin='0,0,12,0'>
            <Border x:Name='track' CornerRadius='12' Background='#39393C'/>
            <Ellipse x:Name='dot' Width='18' Height='18' HorizontalAlignment='Left' Margin='3,0,0,0' Fill='#B4B4B8'/>
          </Grid>
          <ContentPresenter VerticalAlignment='Center'/>
        </StackPanel>
        <ControlTemplate.Triggers><Trigger Property='IsChecked' Value='True'><Setter TargetName='track' Property='Background' Value='#D91C2B'/><Setter TargetName='dot' Property='Fill' Value='#FFFFFF'/><Setter TargetName='dot' Property='Margin' Value='21,0,0,0'/></Trigger></ControlTemplate.Triggers>
      </ControlTemplate></Setter.Value></Setter>
    </Style>
  </Window.Resources>
  <Border BorderBrush='#2B2B2B' BorderThickness='1' Background='#000000'>
    <Grid>
      <Grid.ColumnDefinitions><ColumnDefinition Width='216'/><ColumnDefinition/></Grid.ColumnDefinitions>
      <DockPanel x:Name='Side' Background='#000000' LastChildFill='False'>
        <StackPanel DockPanel.Dock='Top' Margin='22,30,12,26'>
          <TextBlock FontSize='20.5' FontWeight='Black' FontStyle='Italic' FontStretch='SemiExpanded' Text='PROJECTVICE'/>
          <Border Background='#D91C2B' CornerRadius='4' Padding='6,1,7,2' Margin='0,7,0,0' HorizontalAlignment='Left'><TextBlock FontSize='10.5' FontWeight='ExtraBold' Text='BY ZARIUSZ'/></Border>
        </StackPanel>
        <StackPanel x:Name='Steps' DockPanel.Dock='Top' Margin='12,0'/>
        <TextBlock x:Name='Ver' DockPanel.Dock='Bottom' Margin='24,0,0,20' FontSize='12' Foreground='#929292'/>
      </DockPanel>
      <Grid Grid.Column='1'>
        <Grid.RowDefinitions><RowDefinition Height='32'/><RowDefinition/><RowDefinition Height='72'/></Grid.RowDefinitions>
        <Border x:Name='Drag' Background='Transparent'/>
        <StackPanel Orientation='Horizontal' HorizontalAlignment='Right'><Button x:Name='Min' Style='{StaticResource Chrome}' Content='&#xE921;'/><Button x:Name='Close' Style='{StaticResource Chrome}' Content='&#xE8BB;'/></StackPanel>
        <Border Grid.Row='1' Background='#131314' CornerRadius='10,0,0,0'><Border x:Name='Page' Margin='36,24,30,12'/></Border>
        <Border Grid.Row='2' BorderBrush='#29292B' BorderThickness='0,1,0,0'>
          <DockPanel Margin='36,0,18,0' LastChildFill='False'>
            <Button x:Name='Cancel' DockPanel.Dock='Left' Style='{StaticResource Btn}' Background='Transparent' Foreground='#B4B4B8' Padding='0' VerticalAlignment='Center'/>
            <Button x:Name='Next' DockPanel.Dock='Right' Style='{StaticResource Btn}' Background='#D91C2B' Height='44' MinWidth='130' VerticalAlignment='Center'/>
            <Button x:Name='Back' DockPanel.Dock='Right' Style='{StaticResource Btn}' Margin='0,0,10,0' VerticalAlignment='Center'/>
          </DockPanel>
        </Border>
      </Grid>
    </Grid>
  </Border>
</Window>";
}
