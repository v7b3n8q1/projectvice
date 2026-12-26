// A resolution the launcher asks for keeps its any-resolution patches (it was handed back to the title, which has no such mode: 1280x720), and Stretch to full screen in the launcher (LARP_BORDERLESS_STRETCH). Run once from the source root.
import { readFileSync, writeFileSync, readdirSync } from 'node:fs'
const ed = (f, ...rs) => { let s = readFileSync(f, 'utf8'); const nl = s.includes('\r\n'); s = s.replaceAll('\r\n', '\n'); for (const [a, b] of rs) { const n = s.split(a).length - 1; if (n !== 1) throw new Error(`${f}: ${n}x ${a.slice(0, 90)}`); s = s.replace(a, () => b) } writeFileSync(f, nl ? s.replaceAll('\n', '\r\n') : s) }
const L = 'launcher/src/', T = 'launcher/src-tauri/src/'
ed('crates/larp-ultrawide/src/options.rs',
["pub fn hosted(ini: Option<Options>, res: Option<(u32, u32)>) -> Options {\n    let mut o = ini.unwrap_or_default();\n    if let Some(own_res) = larp_own_resolution() {\n",
`pub fn hosted(ini: Option<Options>, res: Option<(u32, u32)>) -> Options {
    hosted_with(ini, res, larp_own_resolution())
}

/// [\`hosted\`] with the resolution larp has of its own (\`own_res\`). A \`res\` is that very one, handed over
/// because the title has no such mode: it stays, or the title falls back to a listed size inside it
/// (1280x720 for 1080x1080).
fn hosted_with(ini: Option<Options>, res: Option<(u32, u32)>, own_res: Option<String>) -> Options {
    let mut o = ini.unwrap_or_default();
    if res.is_some() {
        o.res = res;
        o.hosted = true;
        return o;
    }
    if let Some(own_res) = own_res {
`],
["        leave_resolution_to_larp(&mut o);\n    } else if res.is_some() {\n        o.res = res;\n    }\n    fit_larpcity_series_s(&mut o);\n    o.hosted = true;", "        leave_resolution_to_larp(&mut o);\n    }\n    fit_larpcity_series_s(&mut o);\n    o.hosted = true;"],
["        // An unhosted read (VI-Ultrawide's own start) stays unhosted.\n", `        // The size handed over is larp's own resolution (LARP_RESOLUTION): it is patched in, at any size.
        for size in [(1080, 1080), (1440, 1080), (2560, 1600), (3440, 1440)] {
            let own = Some(format!("{}x{}", size.0, size.1));
            assert_eq!(hosted_with(None, Some(size), own.clone()).res, Some(size));
            assert_eq!(hosted_with(Some(ini()), Some(size), own).res, Some(size));
        }
        // One the title lists comes without a size: the title's own mode, not the ini's.
        assert_eq!(hosted_with(Some(ini()), None, Some("1920x1080".into())).res, None);
        // An unhosted read (VI-Ultrawide's own start) stays unhosted.
`])
ed(T + 'config.rs', ["    pub ultrawide: bool,\n", "    pub ultrawide: bool,\n    /// The picture over the whole monitor whatever its shape, in place of black bars.\n    pub stretch: bool,\n"], ["            ultrawide: false,\n", "            ultrawide: false,\n            stretch: false,\n"])
ed(T + 'process/environment.rs', ["    if launch.vsync {\n", "    if launch.stretch {\n        child.env(\"LARP_BORDERLESS_STRETCH\", \"1\");\n    }\n    if launch.vsync {\n"], ['    "LARP_ULTRAWIDE",\n', '    "LARP_ULTRAWIDE",\n    "LARP_BORDERLESS_STRETCH",\n'])
ed(T + 'diagnostics.rs', ['"ultrawide": opt.ultrawide,', '"ultrawide": opt.ultrawide, "stretch": opt.stretch,'])
ed(T + 'tests_contract.rs', ['"ultrawide": false, "disableNativeMods"', '"ultrawide": false, "stretch": false, "disableNativeMods"'])
ed(L + 'types.ts', ["  ultrawide: boolean\n", "  ultrawide: boolean\n  stretch: boolean\n"])
ed(L + 'controls.ts', ["  {\n    key: 'allowTearing',", "  {\n    key: 'stretch',\n    label: 'Stretch to full screen',\n    description: '',\n    control: 'toggle',\n  },\n  {\n    key: 'allowTearing',"], ["  'ultrawide',\n  'allowTearing',", "  'ultrawide',\n  'stretch',\n  'allowTearing',"])
ed(L + 'pages/settings/sections.ts', ["'resolution', 'ultrawide', 'vsync'", "'resolution', 'stretch', 'ultrawide', 'vsync'"])
ed(L + 'pages/settings/copy.ts', ["  ultrawide: {\n    label: 'Ultrawide',", "  stretch: {\n    label: 'Stretch to full screen',\n    description: 'For a resolution of another shape than your screen, such as 1440x1080: fills the screen instead of leaving black bars. People and cars look wider.',\n  },\n  ultrawide: {\n    label: 'Ultrawide',"])
const K = ['Stretch to full screen', 'For a resolution of another shape than your screen, such as 1440x1080: fills the screen instead of leaving black bars. People and cars look wider.']
const N = {
  pl: ['Rozciągnij na cały ekran', 'Dla rozdzielczości o innych proporcjach niż ekran, np. 1440x1080: obraz wypełnia ekran zamiast zostawiać czarne pasy. Ludzie i auta wyglądają na szersze.'],
  de: ['Auf Vollbild strecken', 'Für Auflösungen mit anderem Seitenverhältnis als der Bildschirm, z. B. 1440x1080: füllt den Bildschirm statt schwarzer Balken. Personen und Autos wirken breiter.'],
  es: ['Estirar a pantalla completa', 'Para una resolución con otra proporción que la pantalla, como 1440x1080: llena la pantalla en vez de dejar barras negras. Personas y coches se ven más anchos.'],
  fr: ['Étirer en plein écran', 'Pour une résolution d’un autre format que l’écran, comme 1440x1080 : remplit l’écran au lieu de laisser des bandes noires. Les personnes et les voitures paraissent plus larges.'],
  it: ['Estendi a schermo intero', 'Per una risoluzione con proporzioni diverse dallo schermo, come 1440x1080: riempie lo schermo invece di lasciare bande nere. Persone e auto appaiono più larghe.'],
  'pt-BR': ['Esticar para tela cheia', 'Para uma resolução com proporção diferente da tela, como 1440x1080: preenche a tela em vez de deixar barras pretas. Pessoas e carros parecem mais largos.'],
  ru: ['Растянуть на весь экран', 'Для разрешения с другими пропорциями, например 1440x1080: заполняет экран вместо чёрных полос. Люди и машины выглядят шире.'],
  tr: ['Tam ekrana uzat', '1440x1080 gibi ekranınızdan farklı oranlı çözünürlükler için: siyah şeritler yerine ekranı doldurur. İnsanlar ve arabalar daha geniş görünür.'],
  ar: ['تمديد إلى ملء الشاشة', 'لدقة بنسبة مختلفة عن شاشتك مثل 1440x1080: تملأ الشاشة بدل الأشرطة السوداء. يبدو الأشخاص والسيارات أعرض.'],
  ja: ['全画面に引き伸ばす', '1440x1080 など画面と比率が異なる解像度で、黒帯を残さず画面いっぱいに表示します。人や車は横に広く見えます。'],
  ko: ['전체 화면으로 늘리기', '1440x1080처럼 화면과 비율이 다른 해상도에서 검은 띠 대신 화면을 채웁니다. 사람과 차가 더 넓어 보입니다.'],
  'zh-CN': ['拉伸至全屏', '用于与屏幕比例不同的分辨率，例如 1440x1080：填满屏幕而不留黑边。人物和车辆会显得更宽。'],
  'zh-TW': ['拉伸至全螢幕', '用於與螢幕比例不同的解析度，例如 1440x1080：填滿螢幕而不留黑邊。人物和車輛會顯得更寬。'],
}
for (const f of readdirSync(L + 'locales')) { const id = f.slice(0, -3), p = L + 'locales/' + f; const c = readFileSync(p, 'utf8'); const m = c.match(/^  "Resolution": .*$/m); if (!m) continue; if (!N[id]) throw new Error(f)
  const nl = c.includes('\r\n') ? '\r\n' : '\n'; writeFileSync(p, c.replace(m[0], () => K.map((k, i) => `  ${JSON.stringify(k)}: ${JSON.stringify(N[id][i])},`).join(nl) + nl + m[0])) }
