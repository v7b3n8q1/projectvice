// The installer in the launcher's look: an icon rail with the mark, cards, the gradient button, and a check of this computer
import fs from 'fs'
const f='projectvice/instalator/Instalator.cs';let s=fs.readFileSync(f,'utf8');const crlf=s.includes('\r\n');s=s.replace(/\r\n/g,'\n')
const ed=(a,b)=>{const n=s.split(a).length-1;if(n!==1)throw Error('x'+n+': '+a.slice(0,110));s=s.replace(a,()=>b)}
const block=(a,z,b)=>{const i=s.indexOf(a),j=s.indexOf(z,i);if(i<0||j<0)throw Error('block '+a.slice(0,80));s=s.slice(0,i)+b+s.slice(j)}
ed(`static readonly Brush Red = B("#D91C2B"), Dim = B("#B4B4B8"), Raised = B("#262628"), Line = B("#29292B"), White = Brushes.White;`,
`static readonly Brush Red = B("#E42539"), Dim = B("#A6A6AE"), Subtle = B("#72727B"), Panel = B("#121214"), Line = B("#29292E"), Ok = B("#4ADE80"), Warn = B("#FBBF24"), White = B("#F4F4F5");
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
    static Border Badge(UIElement inside, double size, string fill) { return new Border { Width = size, Height = size, CornerRadius = new CornerRadius(size * 0.28), Background = B(fill), Child = inside, VerticalAlignment = VerticalAlignment.Center }; }`)
// the rail
block('        step = to; var names = Names; steps.Children.Clear();','        cancel.Content = L("Cancel"',`        step = to; var names = Names; steps.Children.Clear();
        for (int i = 0; i < names.Length; i++)
        {
            var t = T(names[i], 12, i == step ? White : i < step ? Dim : Subtle, FontWeights.SemiBold); t.HorizontalAlignment = HorizontalAlignment.Center; t.TextWrapping = TextWrapping.NoWrap; t.Margin = new Thickness(0, 5, 0, 0);
            var tile = new StackPanel { VerticalAlignment = VerticalAlignment.Center }; tile.Children.Add(Icon(i < step ? Tick : Icons[i], 21, i == step ? Red : i < step ? Ok : Subtle, 1.8)); tile.Children.Add(t);
            steps.Children.Add(new Border { Child = tile, Height = 64, CornerRadius = new CornerRadius(10), Margin = new Thickness(0, 0, 0, 4), BorderThickness = new Thickness(1), Background = i == step ? B("#26E42539") : Brushes.Transparent, BorderBrush = i == step ? B("#73E42539") : Brushes.Transparent });
        }
`)
ed(`L("Done", "Gotowe", "Fertig", "Готово") }; } }
#else`,`L("Done", "Gotowe", "Fertig", "Готово") }; } }
    static readonly string[] Icons = { Home, Paper, Folder, Down, Tick };
#else`)
ed(`L("Uninstall", "Odinstaluj", "Deinstallieren", "Удаление"), L("Removing"`,`L("Uninstall", "Odinstaluj", "Entfernen", "Удаление"), L("Removing"`)
ed(`L("Removing", "Usuwanie", "Entfernen", "Удаляю"), L("Done", "Gotowe", "Fertig", "Готово") }; } }`,`L("Removing", "Usuwanie", "Läuft", "Удаляю"), L("Done", "Gotowe", "Fertig", "Готово") }; } }
    static readonly string[] Icons = { Bin, Down, Tick };`)
ed('var t = T(s, 28, White, FontWeights.ExtraBold); t.Margin = new Thickness(0, 0, 0, 14);','var t = T(s, 26, White, FontWeights.ExtraBold); t.Margin = new Thickness(0, 0, 0, 10);')
// progress
block('        percent = T("0%", 40','    DateTime shown;',`        var c = new StackPanel(); percent = T("0%", 40, White, FontWeights.ExtraBold); percent.Margin = new Thickness(0, 0, 0, 10); c.Children.Add(percent);
        bar = new Border { Background = (Brush)Window.FindResource("Slab"), CornerRadius = new CornerRadius(4), Width = 0, HorizontalAlignment = HorizontalAlignment.Left };
        c.Children.Add(new Border { Background = B("#29292E"), CornerRadius = new CornerRadius(4), Height = 8, Width = Inner, HorizontalAlignment = HorizontalAlignment.Left, Child = bar });
        file = T("", 12.5, Dim, FontWeights.Medium); file.Margin = new Thickness(0, 12, 0, 0); file.TextTrimming = TextTrimming.CharacterEllipsis; file.TextWrapping = TextWrapping.NoWrap; c.Children.Add(file);
        p.Children.Add(Card(c, true));
    }
`)
ed('new DoubleAnimation(440 * part','new DoubleAnimation(Inner * part')
// the first page: what this computer has
ed('    [DllImport("kernel32.dll")] static extern bool IsProcessorFeaturePresent(uint feature);\n',`    [DllImport("kernel32.dll")] static extern bool IsProcessorFeaturePresent(uint feature);
    [DllImport("kernel32.dll")] static extern bool GetPhysicallyInstalledSystemMemory(out ulong kb);
    static object Reg(string key, string name) { try { using (var k = Registry.LocalMachine.OpenSubKey(key)) return k == null ? null : k.GetValue(name); } catch { return null; } }

    // The rows of "This computer": label, what it has, whether that will do (null: not known)
    List<Tuple<string, string, bool?>> Computer()
    {
        var r = new List<Tuple<string, string, bool?>>();
        const string nt = @"SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"; int build; int.TryParse(Reg(nt, "CurrentBuildNumber") as string, out build);
        r.Add(Tuple.Create("Windows", build == 0 ? "?" : (build >= 22000 ? "Windows 11" : build >= 10240 ? "Windows 10" : "Windows") + (Environment.Is64BitOperatingSystem ? ", 64-bit" : ", 32-bit"), build == 0 ? null : (bool?)(build >= 10240 && Environment.Is64BitOperatingSystem)));
        string cpu = (Reg(@"HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0", "ProcessorNameString") as string ?? "?").Trim(); bool avx2 = IsProcessorFeaturePresent(40);
        r.Add(Tuple.Create(L("Processor", "Procesor", "Prozessor", "Процессор"), cpu + (avx2 ? "" : L(" (no AVX2: ProjectVice will not start)", " (brak AVX2: ProjectVice się nie uruchomi)", " (kein AVX2: ProjectVice startet nicht)", " (нет AVX2: ProjectVice не запустится)")), (bool?)avx2));
        // the card with the most memory of its own
        string card = null; long most = -1;
        for (int i = 0; i < 12; i++)
        {
            string k = @"SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e968-e325-11ce-bfc1-08002be10318}\\" + i.ToString("0000"); string n = Reg(k, "DriverDesc") as string; if (n == null) continue;
            object m = Reg(k, "HardwareInformation.qwMemorySize"); long v = m is long ? (long)m : 0; if (v > most) { most = v; card = n; }
        }
        bool known = card != null && System.Text.RegularExpressions.Regex.IsMatch(card, @"(Radeon.*RX [679]\\d{3}|GeForce RTX)", System.Text.RegularExpressions.RegexOptions.IgnoreCase); double gb = most / 1073741824.0;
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
`)
block('            p.Children.Add(Body(L("Needs: Windows 10','            if (oldVersion != null) p.Children.Add(Body(','')
ed('            var seg = new StackPanel { Orientation = Orientation.Horizontal };','            p.Children.Add(ComputerCard());\n            var seg = new StackPanel { Orientation = Orientation.Horizontal };')
ed('new Border { Background = Brushes.Black, CornerRadius = new CornerRadius(8), Padding = new Thickness(3), HorizontalAlignment = HorizontalAlignment.Left, Margin = new Thickness(0, 6, 0, 0), Child = seg }','new Border { Background = Panel, BorderBrush = Line, BorderThickness = new Thickness(1), CornerRadius = new CornerRadius(18), Padding = new Thickness(3), HorizontalAlignment = HorizontalAlignment.Left, Child = seg }')
ed('Height = 212, FontFamily = new FontFamily("Consolas"), FontSize = 10.5, Background = Brushes.Black, Foreground = Dim, BorderThickness = new Thickness(0), Padding = new Thickness(10), VerticalScrollBarVisibility','Height = 268, FontFamily = new FontFamily("Consolas"), FontSize = 11.5, Background = Brushes.Transparent, Foreground = Dim, BorderThickness = new Thickness(0), VerticalScrollBarVisibility')
ed('p.Children.Add(new TextBox { Text = text,','p.Children.Add(Card(new TextBox { Text = text,'); ed('ScrollBarVisibility.Auto });\n            return p;','ScrollBarVisibility.Auto }, false));\n            return p;')
ed('Width = 330, Height = 38, FontSize = 14, Background = Brushes.Black, Foreground = White, CaretBrush = White, BorderThickness = new Thickness(0), Padding = new Thickness(10, 8, 10, 0)','Width = 510, Height = 42, FontSize = 14, Background = B("#0A0A0B"), Foreground = White, CaretBrush = White, BorderBrush = B("#45454D"), BorderThickness = new Thickness(1), Padding = new Thickness(10, 9, 10, 0)')
ed('info.Margin = new Thickness(0, 10, 0, 20)','info.Margin = new Thickness(0, 10, 0, 0)'); ed('B("#F5B93D")','Warn')
ed('browse.Height = 38;','browse.Height = 42; browse.MinWidth = 126;')
ed('            p.Children.Add(row); p.Children.Add(info);\n','            var where = new StackPanel(); where.Children.Add(row); where.Children.Add(info); p.Children.Add(Card(where, false)); var links = new StackPanel();\n')
s=s.replace(/p\.Children\.Add\(Check\(L\("Shortcut on/,'links.Children.Add(Check(L("Shortcut on').replace(/p\.Children\.Add\(Check\(L\("Shortcut in/,'links.Children.Add(Check(L("Shortcut in')
ed('            test(); return p;','            ((FrameworkElement)links.Children[1]).Margin = new Thickness(0); p.Children.Add(Card(links, false)); test(); return p;')
ed('            job = new Installer(dir, desktop, start); Work(() => job.Run(Report), 4, 2); return p;',`#if PODGLAD
            Report(0.63, @"shader-replace\\ffd9788ba9fec033.compute.dxil"); return p;
#else
            job = new Installer(dir, desktop, start); Work(() => job.Run(Report), 4, 2); return p;
#endif`)
block('            p.Children.Add(Body("1. " + L("Pick','            p.Children.Add(Body(L("To remove it',`            p.Children.Add(Step("1", L("Pick the folder with your game.", "Wskaż folder ze swoją grą.", "Wähle den Ordner mit deinem Spiel.", "Выберите папку с вашей игрой.")));
            p.Children.Add(Step("2", L("Settings > Graphics: press Match my PC.", "Ustawienia > Grafika: kliknij Dobierz ustawienia.", "Einstellungen > Grafik: Lass die Einstellungen an deinen PC anpassen.", "Настройки > Графика: подберите настройки под свой ПК.")));
            p.Children.Add(Step("3", L("Press Play. The first start prepares shaders and takes up to about 40 minutes.", "Kliknij Graj. Pierwszy start przygotowuje shadery i trwa do ok. 40 minut.", "Klicke auf Spielen. Der erste Start bereitet Shader vor und dauert bis zu 40 Minuten.", "Нажмите «Играть». Первый запуск готовит шейдеры и длится до 40 минут.")));
`)
ed('            p.Children.Add(Check(L("Open ProjectVice now"','            ((FrameworkElement)p.Children[p.Children.Count - 1]).Margin = new Thickness(0, 6, 0, 14); p.Children.Add(Check(L("Open ProjectVice now"')
// uninstaller
ed('            p.Children.Add(Body(from));\n            p.Children.Add(Body(L("The program, its','            var what = new StackPanel(); what.Children.Add(T(from, 14, White, FontWeights.SemiBold)); var gone = Body(L("The program, its')
s=s.replace(/(var gone = Body\(L\("The program, its[^\n]*?)\)\);\n/,(m,a)=>a+'); gone.Margin = new Thickness(0, 6, 0, 0); what.Children.Add(gone); p.Children.Add(Card(what, true));\n')
ed('            bool k = keep; Work(() => new Remover(from).Run(k, Report), 2, 0); return p;',`#if PODGLAD
            Report(0.4, "shader-replace"); return p;
#else
            bool k = keep; Work(() => new Remover(from).Run(k, Report), 2, 0); return p;
#endif`)
// window
ed("Width='760' Height='500'","Width='860' Height='580'"); ed("Background='#000000' Foreground='#FFFFFF' FontSize='14'","Background='#0A0A0B' Foreground='#F4F4F5' FontSize='14'")
ed("  <Window.Resources>\n","  <Window.Resources>\n    <LinearGradientBrush x:Key='Slab' StartPoint='0,0' EndPoint='1,1'><GradientStop Color='#E73B4D' Offset='0'/><GradientStop Color='#BB1E2F' Offset='1'/></LinearGradientBrush>\n")
ed("Property='Background' Value='#262628'/><Setter Property='Foreground' Value='#FFFFFF'/>","Property='Background' Value='#242428'/><Setter Property='Foreground' Value='#F4F4F5'/>")
ed("CornerRadius='8' Padding='{TemplateBinding Padding}'","CornerRadius='9' Padding='{TemplateBinding Padding}'")
ed("CornerRadius='6' Padding='12,6'","CornerRadius='15' Padding='14,6'"); ed("TargetName='b' Property='Background' Value='#D91C2B'","TargetName='b' Property='Background' Value='{StaticResource Slab}'"); ed("TargetName='track' Property='Background' Value='#D91C2B'","TargetName='track' Property='Background' Value='#E42539'")
block("  <Border BorderBrush='#2B2B2B'",'</Window>";',`  <Border BorderBrush='#29292E' BorderThickness='1' Background='#0A0A0B'>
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
`)
// preview build only: every page in every language to PNG
ed('        try\n        {\n#if UNINSTALLER\n            string self',`#if PODGLAD
        new Application { ShutdownMode = ShutdownMode.OnExplicitShutdown }; new Wizard(@"C:\\Games\\ProjectVice").Shots(args[0]); return 0;
#endif
        try
        {
#if UNINSTALLER
            string self`)
ed('    static Brush B(string c)',`#if PODGLAD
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
    static Brush B(string c)`)
fs.writeFileSync(f,crlf?s.replace(/\n/g,'\r\n'):s);console.log('ok')
