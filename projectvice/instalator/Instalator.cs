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
[assembly: AssemblyVersion("0.1.5.0")]
[assembly: AssemblyFileVersion("0.1.5.0")]
#if UNINSTALLER
[assembly: AssemblyTitle("ProjectVice Uninstall")]
#else
[assembly: AssemblyTitle("ProjectVice Setup")]
#endif

static class Program
{
    public const string Version = "0.1.5";
    public const string Key = @"Software\Microsoft\Windows\CurrentVersion\Uninstall\ProjectVice";
    public const string Manifest = "installed.txt";

    [STAThread]
    static int Main(string[] args)
    {
        Func<string, bool> has = a => args.Any(x => x.Equals(a, StringComparison.OrdinalIgnoreCase));
        Func<string, string> value = a => args.Where(x => x.StartsWith(a, StringComparison.OrdinalIgnoreCase)).Select(x => x.Substring(a.Length).Trim('"')).FirstOrDefault();
#if PODGLAD
        new Application { ShutdownMode = ShutdownMode.OnExplicitShutdown }; new Wizard(@"C:\Games\ProjectVice").Shots(args[0]); return 0;
#endif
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

#if PODGLAD
    public void Shots(string to)
    {
        Window.WindowStartupLocation = WindowStartupLocation.Manual; Window.Left = -4000; Window.ShowInTaskbar = false; Window.Show();
        foreach (string l in Langs) for (int i = 0; i < Names.Length; i++)
        {
            lang = l; Go(i); var f = new System.Windows.Threading.DispatcherFrame(); var t = new System.Windows.Threading.DispatcherTimer { Interval = TimeSpan.FromMilliseconds(650) };
            t.Tick += (s, e) => { t.Stop(); f.Continue = false; }; t.Start(); System.Windows.Threading.Dispatcher.PushFrame(f);
            var v = (FrameworkElement)Window.Content; var b = new System.Windows.Media.Imaging.RenderTargetBitmap((int)v.ActualWidth, (int)v.ActualHeight, 96, 96, PixelFormats.Pbgra32); b.Render(v);
            var e2 = new System.Windows.Media.Imaging.PngBitmapEncoder(); e2.Frames.Add(System.Windows.Media.Imaging.BitmapFrame.Create(b)); using (var o = File.Create(Path.Combine(to, l + "-" + i + ".png"))) e2.Save(o);
        }
    }
#endif
    static Brush B(string c) { var b = (Brush)new BrushConverter().ConvertFromString(c); b.Freeze(); return b; }
    static readonly Brush Red = B("#E42539"), Dim = B("#A6A6AE"), Subtle = B("#72727B"), Panel = B("#121214"), Line = B("#29292E"), Ok = B("#4ADE80"), Warn = B("#FBBF24"), White = B("#F4F4F5");
    const double Inner = 648; // a card's inside
    // stroked icons on a 24 by 24 grid
    const string Home = "M3,11 L12,3.5 L21,11 M5.5,9.5 V20 H18.5 V9.5 M10,20 V14 H14 V20", Paper = "M14,3 H6 V21 H18 V7 Z M14,3 V7 H18 M9,12 H15 M9,16 H13", Folder = "M3,19 V5.5 H9.5 L11.5,8 H21 V19 Z",
        Down = "M12,3.5 V15 M7,10.5 L12,15.5 L17,10.5 M4,20 H20", Tick = "M4.5,12.5 L10,18 L19.5,7", Bin = "M4,7 H20 M9,7 V4 H15 V7 M6.5,7 L7.5,20.5 H16.5 L17.5,7", Bang = "M12,5 V13.5 M12,18 V18.6";
    static UIElement Icon(string data, double size, Brush c, double width)
    {
        var p = new System.Windows.Shapes.Path { Data = Geometry.Parse(data), Stroke = c, StrokeThickness = width, StrokeLineJoin = PenLineJoin.Round, StrokeStartLineCap = PenLineCap.Round, StrokeEndLineCap = PenLineCap.Round };
        var g = new Canvas { Width = 24, Height = 24 }; g.Children.Add(p); return new Viewbox { Width = size, Height = size, Child = g };
    }
    static Border Card(UIElement inside, bool lit)
    {
        Brush fill = lit ? new LinearGradientBrush((Color)ColorConverter.ConvertFromString("#351519"), (Color)ColorConverter.ConvertFromString("#121214"), new Point(0, 0), new Point(0.62, 0.3)) : Panel;
        return new Border { Child = inside, Background = fill, BorderBrush = lit ? B("#6B1F2A") : Line, BorderThickness = new Thickness(1), CornerRadius = new CornerRadius(12), Padding = new Thickness(18, 15, 18, 15), Margin = new Thickness(0, 0, 0, 14) };
    }
    static Border Badge(UIElement inside, double size, string fill) { return new Border { Width = size, Height = size, CornerRadius = new CornerRadius(size * 0.28), Background = B(fill), Child = inside, VerticalAlignment = VerticalAlignment.Center }; }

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
        string free; if (oldVersion == null && Installer.Problem(dir, out free) == "other" && free != null) dir = free; // the usual folder holds other files: one of its own inside it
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
    static readonly string[] Icons = { Home, Paper, Folder, Down, Tick };
#else
    string[] Names { get { return new[] { L("Uninstall", "Odinstaluj", "Entfernen", "Удаление"), L("Removing", "Usuwanie", "Läuft", "Удаляю"), L("Done", "Gotowe", "Fertig", "Готово") }; } }
    static readonly string[] Icons = { Bin, "M6,6 L18,18 M18,6 L6,18", Tick };
#endif

    public void Go(int to)
    {
        step = to; var names = Names; steps.Children.Clear();
        for (int i = 0; i < names.Length; i++)
        {
            var t = T(names[i], 12, i == step ? White : i < step ? Dim : Subtle, FontWeights.SemiBold); t.HorizontalAlignment = HorizontalAlignment.Center; t.TextWrapping = TextWrapping.NoWrap; t.Margin = new Thickness(0, 5, 0, 0);
            var tile = new StackPanel { VerticalAlignment = VerticalAlignment.Center }; tile.Children.Add(Icon(i < step ? Tick : Icons[i], 21, i == step ? Red : i < step ? Ok : Subtle, 1.8)); tile.Children.Add(t);
            steps.Children.Add(new Border { Child = tile, Height = 64, CornerRadius = new CornerRadius(10), Margin = new Thickness(0, 0, 0, 4), BorderThickness = new Thickness(1), Background = i == step ? B("#26E42539") : Brushes.Transparent, BorderBrush = i == step ? B("#73E42539") : Brushes.Transparent });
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
        var p = new StackPanel(); var t = T(s, 26, White, FontWeights.ExtraBold); t.Margin = new Thickness(0, 0, 0, 10); p.Children.Add(t); return p;
    }

    void Progress(StackPanel p)
    {
        back.Visibility = Visibility.Collapsed; next.Visibility = Visibility.Collapsed;
        var c = new StackPanel(); percent = T("0%", 40, White, FontWeights.ExtraBold); percent.Margin = new Thickness(0, 0, 0, 10); c.Children.Add(percent);
        bar = new Border { Background = (Brush)Window.FindResource("Slab"), CornerRadius = new CornerRadius(4), Width = 0, HorizontalAlignment = HorizontalAlignment.Left };
        c.Children.Add(new Border { Background = B("#29292E"), CornerRadius = new CornerRadius(4), Height = 8, Width = Inner, HorizontalAlignment = HorizontalAlignment.Left, Child = bar });
        file = T("", 12.5, Dim, FontWeights.Medium); file.Margin = new Thickness(0, 12, 0, 0); file.TextTrimming = TextTrimming.CharacterEllipsis; file.TextWrapping = TextWrapping.NoWrap; c.Children.Add(file);
        p.Children.Add(Card(c, true));
    }
    DateTime shown;
    void Report(double part, string name)
    {
        if (part < 1 && (DateTime.Now - shown).TotalMilliseconds < 40) return; shown = DateTime.Now;
        Window.Dispatcher.BeginInvoke((Action)(() =>
        {
            percent.Text = Math.Floor(part * 100) + "%"; file.Text = name;
            bar.BeginAnimation(FrameworkElement.WidthProperty, new DoubleAnimation(Inner * part, TimeSpan.FromMilliseconds(120)));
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
    [DllImport("kernel32.dll")] static extern bool GetPhysicallyInstalledSystemMemory(out ulong kb);
    static object Reg(string key, string name) { try { using (var k = Registry.LocalMachine.OpenSubKey(key)) return k == null ? null : k.GetValue(name); } catch { return null; } }

    // The rows of "This computer": label, what it has, whether that will do (null: not known)
    List<Tuple<string, string, bool?>> Computer()
    {
        var r = new List<Tuple<string, string, bool?>>();
        const string nt = @"SOFTWARE\Microsoft\Windows NT\CurrentVersion"; int build; int.TryParse(Reg(nt, "CurrentBuildNumber") as string, out build);
        r.Add(Tuple.Create("Windows", build == 0 ? "?" : (build >= 22000 ? "Windows 11" : build >= 10240 ? "Windows 10" : "Windows") + (Environment.Is64BitOperatingSystem ? ", 64-bit" : ", 32-bit"), build == 0 ? null : (bool?)(build >= 10240 && Environment.Is64BitOperatingSystem)));
        string cpu = (Reg(@"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString") as string ?? "?").Trim(); bool avx2 = IsProcessorFeaturePresent(40);
        r.Add(Tuple.Create(L("Processor", "Procesor", "Prozessor", "Процессор"), cpu + (avx2 ? "" : L(" (no AVX2: ProjectVice will not start)", " (brak AVX2: ProjectVice się nie uruchomi)", " (kein AVX2: ProjectVice startet nicht)", " (нет AVX2: ProjectVice не запустится)")), (bool?)avx2));
        // the card with the most memory of its own
        string card = null; long most = -1;
        for (int i = 0; i < 12; i++)
        {
            string k = @"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\" + i.ToString("0000"); string n = Reg(k, "DriverDesc") as string; if (n == null) continue;
            object m = Reg(k, "HardwareInformation.qwMemorySize"); long v = m is long ? (long)m : 0; if (v > most) { most = v; card = n; }
        }
        bool known = card != null && System.Text.RegularExpressions.Regex.IsMatch(card, @"(Radeon.*RX [679]\d{3}|GeForce RTX)", System.Text.RegularExpressions.RegexOptions.IgnoreCase); double gb = most / 1073741824.0;
        r.Add(Tuple.Create(L("Graphics card", "Karta graficzna", "Grafikkarte", "Видеокарта"), card == null ? "?" : card + (gb >= 1 ? ", " + Math.Round(gb) + " GB" : ""), card == null ? null : (bool?)(known && gb > 7.4)));
        ulong kb; bool ram = GetPhysicallyInstalledSystemMemory(out kb); double have = kb / 1048576.0;
        r.Add(Tuple.Create(L("Memory", "Pamięć RAM", "Arbeitsspeicher", "Память"), ram ? Math.Round(have) + " GB" : "?", ram ? (bool?)(have > 15) : null));
        return r;
    }
    Border ComputerCard()
    {
        var rows = Computer(); var all = new StackPanel(); bool good = rows.All(x => x.Item3 == true);
        var head = new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(0, 0, 0, 10) }; var tick = Icon(good ? Tick : Bang, 20, good ? Ok : Warn, 2.2); var badge = Badge(tick, 40, good ? "#294ADE80" : "#29FBBF24"); badge.Margin = new Thickness(0, 0, 14, 0); head.Children.Add(badge);
        var words = new StackPanel { VerticalAlignment = VerticalAlignment.Center }; words.Children.Add(T(good ? L("This computer is ready", "Ten komputer się nadaje", "Dieser PC ist geeignet", "Этот компьютер подходит") : L("Check this computer", "Sprawdź ten komputer", "Prüfe diesen PC", "Проверьте этот компьютер"), 16, White, FontWeights.ExtraBold));
        words.Children.Add(T(L("Needed: Radeon RX 6000 or GeForce RTX, 8 GB, and 16 GB of RAM.", "Potrzeba: Radeon RX 6000 lub GeForce RTX, 8 GB, i 16 GB RAM.", "Nötig: Radeon RX 6000 oder GeForce RTX, 8 GB, und 16 GB RAM.", "Нужно: Radeon RX 6000 или GeForce RTX, 8 ГБ, и 16 ГБ ОЗУ."), 13, Dim, FontWeights.Medium)); head.Children.Add(words); all.Children.Add(head);
        foreach (var x in rows)
        {
            var row = new Grid { Height = 27 }; row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(150) }); row.ColumnDefinitions.Add(new ColumnDefinition()); row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(22) });
            var a = T(x.Item1, 13, Dim, FontWeights.Medium); var b = T(x.Item2, 13, White, FontWeights.SemiBold); b.TextWrapping = TextWrapping.NoWrap; b.TextTrimming = TextTrimming.CharacterEllipsis; var m = Icon(x.Item3 == true ? Tick : Bang, 15, x.Item3 == true ? Ok : Warn, 2.6);
            a.VerticalAlignment = b.VerticalAlignment = VerticalAlignment.Center; ((FrameworkElement)m).VerticalAlignment = VerticalAlignment.Center; Grid.SetColumn(b, 1); Grid.SetColumn(m, 2); row.Children.Add(a); row.Children.Add(b); row.Children.Add(m); all.Children.Add(row);
        }
        return Card(all, false);
    }
    Border Step(string n, string text)
    {
        var row = new DockPanel(); var k = T(n, 14, Red, FontWeights.ExtraBold); k.HorizontalAlignment = HorizontalAlignment.Center; k.VerticalAlignment = VerticalAlignment.Center; var badge = Badge(k, 30, "#33E42539"); badge.Margin = new Thickness(0, 0, 14, 0); row.Children.Add(badge);
        var t = T(text, 14, White, FontWeights.SemiBold); t.VerticalAlignment = VerticalAlignment.Center; row.Children.Add(t); var c = Card(row, false); c.Padding = new Thickness(14, 10, 14, 10); c.Margin = new Thickness(0, 0, 0, 8); return c;
    }

    StackPanel Build()
    {
        if (step == 0)
        {
            var p = Title(oldVersion == null ? "ProjectVice " + Program.Version : L("Update ProjectVice", "Aktualizacja ProjectVice", "ProjectVice aktualisieren", "Обновление ProjectVice"));
            p.Children.Add(Body(L("Runs your own copy of the Xbox Series game on a Windows PC. No game files are included: you pick the game folder after the installation.",
                "Uruchamia twoją kopię gry z Xbox Series na komputerze z Windows. Plików gry tu nie ma: folder gry wskażesz po instalacji.",
                "Startet deine eigene Kopie des Xbox-Series-Spiels auf einem Windows-PC. Spieldateien sind nicht dabei: Den Spielordner wählst du nach der Installation.",
                "Запускает вашу копию игры для Xbox Series на ПК с Windows. Файлов игры здесь нет: папку игры вы выберете после установки.")));
            if (oldVersion != null) p.Children.Add(Body(L("Installed now: {0}. Your saves and settings stay.", "Teraz zainstalowana: {0}. Zapisy i ustawienia zostaną.", "Derzeit installiert: {0}. Spielstände und Einstellungen bleiben.", "Сейчас установлена: {0}. Сохранения и настройки останутся.").Replace("{0}", oldVersion)));
            p.Children.Add(ComputerCard());
            var seg = new StackPanel { Orientation = Orientation.Horizontal };
            string[] names = { "English", "Polski", "Deutsch", "Русский" };
            for (int i = 0; i < 4; i++)
            {
                string l = Langs[i]; var r = new RadioButton { Content = names[i], IsChecked = l == lang, Style = (Style)Window.FindResource("Seg"), GroupName = "lang" };
                r.Click += (s, e) => { lang = l; Go(0); }; seg.Children.Add(r);
            }
            p.Children.Add(new Border { Background = Panel, BorderBrush = Line, BorderThickness = new Thickness(1), CornerRadius = new CornerRadius(18), Padding = new Thickness(3), HorizontalAlignment = HorizontalAlignment.Left, Child = seg });
            return p;
        }
        if (step == 1)
        {
            back.Visibility = Visibility.Visible;
            var p = Title(L("Free software, GPL-3.0", "Wolne oprogramowanie, GPL-3.0", "Freie Software, GPL-3.0", "Свободная программа, GPL-3.0"));
            p.Children.Add(Body(L("You may use, share and change ProjectVice under this license. It comes with no warranty.", "Możesz używać ProjectVice, udostępniać go i zmieniać na zasadach tej licencji. Nie ma na niego gwarancji.", "Du darfst ProjectVice unter dieser Lizenz nutzen, weitergeben und ändern. Es gibt keine Gewährleistung.", "ProjectVice можно использовать, распространять и изменять по этой лицензии. Гарантий нет.")));
            string text; using (var r = new StreamReader(Program.Resource("license.txt"))) text = r.ReadToEnd();
            p.Children.Add(Card(new TextBox { Text = text, IsReadOnly = true, Height = 268, FontFamily = new FontFamily("Consolas"), FontSize = 11.5, Background = Brushes.Transparent, Foreground = Dim, BorderThickness = new Thickness(0), VerticalScrollBarVisibility = ScrollBarVisibility.Auto }, false));
            return p;
        }
        if (step == 2)
        {
            back.Visibility = Visibility.Visible; next.Content = oldVersion == null ? L("Install", "Instaluj", "Installieren", "Установить") : L("Update", "Aktualizuj", "Aktualisieren", "Обновить");
            var p = Title(L("Where to install", "Gdzie zainstalować", "Wohin installieren", "Куда установить"));
            p.Children.Add(Body(L("Prepared shaders and saves are kept in this folder too.", "W tym folderze będą też przygotowane shadery i zapisy.", "In diesem Ordner liegen später auch die vorbereiteten Shader und Spielstände.", "В этой папке будут и подготовленные шейдеры, и сохранения.")));
            var info = T("", 13, Dim, FontWeights.Medium); info.Margin = new Thickness(0, 10, 0, 0);
            var box = new TextBox { Text = dir, Width = 510, Height = 42, FontSize = 14, Foreground = White, CaretBrush = White, Style = (Style)Window.FindResource("Field") };
            Action test = () =>
            {
                string better, why = Installer.Problem(dir, out better); long free = -1;
                try { free = new DriveInfo(Path.GetPathRoot(Path.GetFullPath(dir))).AvailableFreeSpace; } catch { if (why == null) why = "path"; }
                double needGb = Installer.Need() / 1e9 + 12;
                info.Foreground = why == null && free > needGb * 1e9 ? Dim : Warn; next.IsEnabled = why == null && free > Installer.Need() * 1.1;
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
            browse.Height = 42; browse.MinWidth = 126; browse.Margin = new Thickness(8, 0, 0, 0);
            var row = new StackPanel { Orientation = Orientation.Horizontal }; row.Children.Add(box); row.Children.Add(browse);
            var where = new StackPanel(); where.Children.Add(row); where.Children.Add(info); p.Children.Add(Card(where, false)); var links = new StackPanel();
            links.Children.Add(Check(L("Shortcut on the desktop", "Skrót na pulpicie", "Verknüpfung auf dem Desktop", "Ярлык на рабочем столе"), desktop, v => desktop = v));
            links.Children.Add(Check(L("Shortcut in the Start menu", "Skrót w menu Start", "Verknüpfung im Startmenü", "Ярлык в меню «Пуск»"), start, v => start = v));
            ((FrameworkElement)links.Children[1]).Margin = new Thickness(0); p.Children.Add(Card(links, false)); test(); return p;
        }
        if (step == 3)
        {
            var p = Title(L("Installing", "Instaluję", "Wird installiert", "Установка")); Progress(p);
#if PODGLAD
            Report(0.63, @"shader-replace\ffd9788ba9fec033.compute.dxil"); return p;
#else
            job = new Installer(dir, desktop, start); Work(() => job.Run(Report), 4, 2); return p;
#endif
        }
        {
            cancel.Visibility = Visibility.Collapsed; next.Content = L("Finish", "Zakończ", "Fertigstellen", "Готово");
            var p = Title(L("ProjectVice is installed", "ProjectVice jest zainstalowany", "ProjectVice ist installiert", "ProjectVice установлен"));
            p.Children.Add(Step("1", L("Pick the folder with your game.", "Wskaż folder ze swoją grą.", "Wähle den Ordner mit deinem Spiel.", "Выберите папку с вашей игрой.")));
            p.Children.Add(Step("2", L("Settings > Graphics: press Match my PC.", "Ustawienia > Grafika: kliknij Dobierz ustawienia.", "Einstellungen > Grafik: Lass die Einstellungen an deinen PC anpassen.", "Настройки > Графика: подберите настройки под свой ПК.")));
            p.Children.Add(Step("3", L("Press Play. The first start prepares shaders and takes up to about 40 minutes.", "Kliknij Graj. Pierwszy start przygotowuje shadery i trwa do ok. 40 minut.", "Klicke auf Spielen. Der erste Start bereitet Shader vor und dauert bis zu 40 Minuten.", "Нажмите «Играть». Первый запуск готовит шейдеры и длится до 40 минут.")));
            p.Children.Add(Body(L("To remove it: Windows Settings > Apps > ProjectVice.", "Odinstalowanie: Ustawienia Windows > Aplikacje > ProjectVice.", "Zum Entfernen: Windows-Einstellungen > Apps > ProjectVice.", "Удаление: Параметры Windows > Приложения > ProjectVice.")));
            ((FrameworkElement)p.Children[p.Children.Count - 1]).Margin = new Thickness(0, 6, 0, 14); p.Children.Add(Check(L("Open ProjectVice now", "Otwórz teraz ProjectVice", "ProjectVice jetzt öffnen", "Открыть ProjectVice сейчас"), open, v => open = v));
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
            var what = new StackPanel(); what.Children.Add(T(from, 14, White, FontWeights.SemiBold)); var gone = Body(L("The program, its shortcuts and the prepared shaders are removed. Your game is not touched.", "Usunięte zostaną program, skróty i przygotowane shadery. Twoja gra zostaje nietknięta.", "Das Programm, seine Verknüpfungen und die vorbereiteten Shader werden entfernt. Dein Spiel bleibt unberührt.", "Будут удалены программа, ярлыки и подготовленные шейдеры. Сама игра не затрагивается.")); gone.Margin = new Thickness(0, 6, 0, 0); what.Children.Add(gone); p.Children.Add(Card(what, true));
            p.Children.Add(Check(L("Keep my saves and settings", "Zostaw moje zapisy i ustawienia", "Spielstände und Einstellungen behalten", "Оставить сохранения и настройки"), keep, v => keep = v));
            return p;
        }
        if (step == 1)
        {
            var p = Title(L("Removing", "Usuwam", "Wird entfernt", "Удаляю")); cancel.Visibility = Visibility.Collapsed; Progress(p);
#if PODGLAD
            Report(0.4, "shader-replace"); return p;
#else
            bool k = keep; Work(() => new Remover(from).Run(k, Report), 2, 0); return p;
#endif
        }
        {
            cancel.Visibility = Visibility.Collapsed; next.Content = L("Close", "Zamknij", "Schließen", "Закрыть");
            var p = Title(L("ProjectVice is removed", "ProjectVice został usunięty", "ProjectVice ist entfernt", "ProjectVice удалён"));
            p.Children.Add(Card(T(L("The program and its shortcuts are gone. Your game was not touched.", "Program i skróty zostały usunięte. Twoja gra zostaje nietknięta.", "Das Programm und seine Verknüpfungen sind entfernt. Dein Spiel bleibt unberührt.", "Программа и ярлыки удалены. Сама игра не затронута."), 14, White, FontWeights.SemiBold), false));
            if (keep && Directory.Exists(Path.Combine(from, "data"))) p.Children.Add(Body(L("Your saves are still in ", "Twoje zapisy są nadal w ", "Deine Spielstände liegen noch in ", "Ваши сохранения остались в ") + Path.Combine(from, "data")));
            return p;
        }
    }
    void Next() { if (step == 2) Window.Close(); else Go(step + 1); }
#endif

    const string Xaml = @"
<Window xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml'
        Title='ProjectVice' Width='860' Height='580' ResizeMode='CanMinimize' WindowStyle='None' Background='#0A0A0B' Foreground='#F4F4F5' FontSize='14' FontWeight='Medium'
        WindowStartupLocation='CenterScreen' UseLayoutRounding='True' SnapsToDevicePixels='True'>
  <WindowChrome.WindowChrome><WindowChrome CaptionHeight='0' ResizeBorderThickness='0' GlassFrameThickness='0' CornerRadius='12'/></WindowChrome.WindowChrome>
  <Window.Resources>
    <Style TargetType='ScrollBar'><Setter Property='Width' Value='8'/><Setter Property='MinWidth' Value='8'/><Setter Property='Template'><Setter.Value><ControlTemplate TargetType='ScrollBar'>
      <Border Background='#1A1A1D' CornerRadius='4'><Track x:Name='PART_Track' IsDirectionReversed='True'><Track.Thumb><Thumb><Thumb.Template><ControlTemplate TargetType='Thumb'><Border Background='#55555E' CornerRadius='4'/></ControlTemplate></Thumb.Template></Thumb></Track.Thumb></Track></Border>
    </ControlTemplate></Setter.Value></Setter></Style>
    <Style x:Key='Field' TargetType='TextBox'><Setter Property='Template'><Setter.Value><ControlTemplate TargetType='TextBox'>
      <Border Background='#0A0A0B' BorderBrush='#45454D' BorderThickness='1' CornerRadius='9' Padding='10,0'><ScrollViewer x:Name='PART_ContentHost' VerticalAlignment='Center'/></Border>
    </ControlTemplate></Setter.Value></Setter></Style>
    <LinearGradientBrush x:Key='Slab' StartPoint='0,0' EndPoint='1,1'><GradientStop Color='#E73B4D' Offset='0'/><GradientStop Color='#BB1E2F' Offset='1'/></LinearGradientBrush>
    <Style x:Key='Btn' TargetType='Button'>
      <Setter Property='Background' Value='#242428'/><Setter Property='Foreground' Value='#F4F4F5'/><Setter Property='FontWeight' Value='SemiBold'/><Setter Property='Cursor' Value='Hand'/>
      <Setter Property='Height' Value='40'/><Setter Property='Padding' Value='20,0'/>
      <Setter Property='Template'><Setter.Value><ControlTemplate TargetType='Button'>
        <Border x:Name='b' Background='{TemplateBinding Background}' CornerRadius='9' Padding='{TemplateBinding Padding}'><ContentPresenter HorizontalAlignment='Center' VerticalAlignment='Center'/></Border>
        <ControlTemplate.Triggers>
          <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='b' Property='Opacity' Value='0.85'/></Trigger>
          <Trigger Property='IsEnabled' Value='False'><Setter TargetName='b' Property='Opacity' Value='0.35'/></Trigger>
        </ControlTemplate.Triggers></ControlTemplate></Setter.Value></Setter>
    </Style>
    <Style x:Key='Chrome' TargetType='Button' BasedOn='{StaticResource Btn}'><Setter Property='Background' Value='Transparent'/><Setter Property='Foreground' Value='#B4B4B8'/><Setter Property='Height' Value='32'/><Setter Property='Padding' Value='16,0'/><Setter Property='FontFamily' Value='Segoe Fluent Icons, Segoe MDL2 Assets'/><Setter Property='FontSize' Value='10'/></Style>
    <Style x:Key='Seg' TargetType='RadioButton'>
      <Setter Property='Foreground' Value='#B4B4B8'/><Setter Property='FontSize' Value='13'/><Setter Property='FontWeight' Value='SemiBold'/><Setter Property='Cursor' Value='Hand'/>
      <Setter Property='Template'><Setter.Value><ControlTemplate TargetType='RadioButton'>
        <Border x:Name='b' Background='Transparent' CornerRadius='15' Padding='14,6'><ContentPresenter/></Border>
        <ControlTemplate.Triggers><Trigger Property='IsChecked' Value='True'><Setter TargetName='b' Property='Background' Value='{StaticResource Slab}'/><Setter Property='Foreground' Value='#FFFFFF'/></Trigger></ControlTemplate.Triggers>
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
        <ControlTemplate.Triggers><Trigger Property='IsChecked' Value='True'><Setter TargetName='track' Property='Background' Value='#E42539'/><Setter TargetName='dot' Property='Fill' Value='#FFFFFF'/><Setter TargetName='dot' Property='Margin' Value='21,0,0,0'/></Trigger></ControlTemplate.Triggers>
      </ControlTemplate></Setter.Value></Setter>
    </Style>
  </Window.Resources>
  <Border BorderBrush='#29292E' BorderThickness='1' Background='#0A0A0B'>
    <Grid>
      <Grid.ColumnDefinitions><ColumnDefinition Width='108'/><ColumnDefinition/></Grid.ColumnDefinitions>
      <Border x:Name='Side' Background='#121214' BorderBrush='#29292E' BorderThickness='0,0,1,0'>
        <DockPanel LastChildFill='False'>
          <StackPanel DockPanel.Dock='Top' Margin='0,20,0,20' HorizontalAlignment='Center'>
            <Viewbox Width='50' Height='41'><Canvas Width='188' Height='150'><Canvas.RenderTransform><TranslateTransform X='-38' Y='-56'/></Canvas.RenderTransform>
              <Path Fill='#F4F4F5' Data='M38,56 H92 L127,156 L110,206 H99 Z'/><Path Fill='#E42539' Data='M117,206 L169,56 H226 L213,82 H181 L174,101 H204 L191,127 H165 L158,146 H182 L152,206 Z'/></Canvas></Viewbox>
            <TextBlock Margin='0,9,0,0' FontSize='13.5' FontWeight='ExtraBold' HorizontalAlignment='Center' Text='ProjectVice'/>
          </StackPanel>
          <StackPanel x:Name='Steps' DockPanel.Dock='Top' Margin='9,0'/>
          <StackPanel DockPanel.Dock='Bottom' Margin='10,0,10,14'>
            <Border Height='1' Background='#29292E' Margin='0,0,0,10'/><TextBlock FontSize='12' FontWeight='Bold' HorizontalAlignment='Center' Text='by zariusz'/>
          </StackPanel>
        </DockPanel>
      </Border>
      <Grid Grid.Column='1'>
        <Grid.RowDefinitions><RowDefinition Height='34'/><RowDefinition/><RowDefinition Height='88'/></Grid.RowDefinitions>
        <Border x:Name='Drag' Background='Transparent'/>
        <StackPanel Orientation='Horizontal' HorizontalAlignment='Right'><Button x:Name='Min' Style='{StaticResource Chrome}' Content='&#xE921;'/><Button x:Name='Close' Style='{StaticResource Chrome}' Content='&#xE8BB;'/></StackPanel>
        <Border x:Name='Page' Grid.Row='1' Margin='32,10,32,0'/>
        <Border Grid.Row='2' Margin='32,0,32,20' Background='#121214' BorderBrush='#29292E' BorderThickness='1' CornerRadius='14'>
          <DockPanel Margin='18,0,12,0' LastChildFill='False'>
            <Button x:Name='Cancel' DockPanel.Dock='Left' Style='{StaticResource Btn}' Background='Transparent' Foreground='#A6A6AE' Padding='0' VerticalAlignment='Center'/>
            <Button x:Name='Next' DockPanel.Dock='Right' Style='{StaticResource Btn}' Background='{StaticResource Slab}' Height='44' MinWidth='150' FontSize='15' FontWeight='ExtraBold' VerticalAlignment='Center'/>
            <Button x:Name='Back' DockPanel.Dock='Right' Style='{StaticResource Btn}' Height='44' Margin='0,0,10,0' VerticalAlignment='Center'/>
            <TextBlock x:Name='Ver' DockPanel.Dock='Right' Margin='0,0,16,0' FontSize='12.5' Foreground='#72727B' VerticalAlignment='Center'/>
          </DockPanel>
        </Border>
      </Grid>
    </Grid>
  </Border>
</Window>";
}
