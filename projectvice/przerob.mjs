// Turns vodka-rdna 1.5.0-pre.2's launcher (GPL-3.0-or-later) into ProjectVice's: name, look, own log name. Engine sources are untouched.
// Run once on a fresh copy: node przerob.mjs <source root>. Look and mark come from ProjectVice 2.0's znak.mjs and wyglad.mjs.
import { readFileSync, writeFileSync, readdirSync, statSync, copyFileSync, rmSync } from 'node:fs'
import { join, extname } from 'node:path'
const here = import.meta.dirname, root = process.argv[2]
const read = f => readFileSync(join(root, f), 'utf8').replaceAll('\r\n', '\n'), write = (f, t) => writeFileSync(join(root, f), t)
const once = (f, pairs) => { let t = read(f); for (const [a, b] of pairs) { const n = t.split(a).length - 1; if (n !== 1) throw new Error(`${f}: ${n} places for: ${a.slice(0, 90)}`); t = t.replace(a, () => b) } write(f, t) }
const cut = (f, a, b, put, from = 0) => { const t = read(f), i = t.indexOf(a, from), j = t.indexOf(b, i); if (i < 0 || j < 0) throw new Error(`${f}: no block ${a.slice(0, 60)}`); write(f, t.slice(0, i) + put + t.slice(j)) }
const walk = d => readdirSync(join(root, d)).flatMap(n => { const p = `${d}/${n}`; return statSync(join(root, p)).isDirectory() ? (['target', 'node_modules', 'dist', 'linux'].includes(n) ? [] : walk(p)) : [p] })

// ---- colours, splash and mark: the same edits as ProjectVice 2.0's port.mjs
const mark = (w, h, cls) => `<svg class="${cls}" xmlns="http://www.w3.org/2000/svg" viewBox="30 48 204 166" width="${w}" height="${h}" aria-hidden="true"><path class="pv-v" fill="var(--fg, #f4f4f5)" d="M38 56H92L127 156L110 206H99Z"/><path class="pv-r" fill="var(--accent, #e5263a)" d="M117 206L169 56H226L213 82H181L174 101H204L191 127H165L158 146H182L152 206Z"/></svg>`
const colours = { bg: '#0a0a0b', 'bg-elevated': '#121214', surface: '#1a1a1d', 'surface-hover': '#242428', border: '#29292e', 'border-strong': '#45454d', fg: '#f4f4f5', 'fg-muted': '#a6a6ae', 'fg-subtle': '#72727b', accent: '#e5263a', 'accent-fg': '#ffffff', ok: '#4ade80', warn: '#fbbf24', danger: '#ff8f86' }
const old = { bg: '#0c0b0a', 'bg-elevated': '#141210', surface: '#1c1917', 'surface-hover': '#26221f', border: '#2a2522', 'border-strong': '#433b35', fg: '#f5f2ee', 'fg-muted': '#a89f96', 'fg-subtle': '#736a62', accent: '#f97316', 'accent-fg': '#140900', ok: '#4ade80', warn: '#fbbf24', danger: '#f87171' }
const recolour = (f, from, to) => { const t = read(f), i = t.indexOf(from), j = t.indexOf(to, i); if (i < 0 || j < 0) throw new Error(`${f}: no block ${from}`); let b = t.slice(i, j), n = 0
  for (const k of Object.keys(old)) if (b.includes(old[k])) { b = b.replaceAll(old[k], colours[k]); n++ }
  if (n < 13) throw new Error(`${f}: only ${n} colours`); write(f, t.slice(0, i) + b + t.slice(j)) }
recolour('launcher/src/palette.ts', "id: 'ember'", "id: 'obsidian'"); recolour('launcher/src/theme.css', ':root[data-theme="ember"]', ':root[data-theme="obsidian"]')
once('launcher/src/palette.ts', [["name: 'VODKA',", "name: 'ProjectVice',"], ["tagline: 'Dark volcanic charcoal & orange',", "tagline: 'Black & red',"]])
for (const f of walk('launcher/src').concat(walk('launcher/public')).filter(f => /\.(css|ts)$/.test(f) && !/palette\.ts$/.test(f)).concat('launcher/index.html', 'launcher/src-tauri/tauri.conf.json')) { const t0 = read(f)
  const t = t0.replaceAll('#f97316', colours.accent).replaceAll('#ff7412', colours.accent).replaceAll('#0c0b0a', colours.bg).replaceAll('#141210', colours['bg-elevated']).replaceAll('#f5f2ee', colours.fg); if (t !== t0) write(f, t) }
{ let t = read('launcher/index.html'); const i = t.indexOf('<svg class="boot-splash-mark"'), j = t.indexOf('</svg>', i) + 6; if (i < 0) throw new Error('splash'); t = t.slice(0, i) + mark(150, 122, 'boot-splash-mark') + t.slice(j); write('launcher/index.html', t.replace('/brand/H5-mini.svg', '/brand/ProjectVice.svg')) }
write('launcher/public/boot-splash.css', read('launcher/public/boot-splash.css').replace('width: 124px;\n  height: 124px;\n  aspect-ratio: 360 / 363;', 'width: 150px;\n  height: 122px;\n  overflow: visible;').replaceAll('.dawn-sky', '.boot-splash-mark path'))
{ const f = 'launcher/src/brand-dawn.css', t = read(f), i = t.indexOf('.boot-splash.is-playing .dawn-sky{'); if (i < 0) throw new Error('splash css')
  write(f, t.slice(0, i).replace('VODKA Dawn startup splash (from Dawn.svg).', 'ProjectVice startup splash.') + `.boot-splash.is-playing .pv-v{animation:pv-v 420ms cubic-bezier(0.2,0.82,0.22,1) backwards}
.boot-splash.is-playing .pv-r{animation:pv-r 420ms 40ms cubic-bezier(0.2,0.82,0.22,1) backwards}
@keyframes pv-v{from{opacity:0;transform:translateX(-46px)}to{opacity:1;transform:none}}
@keyframes pv-r{from{opacity:0;transform:translateX(64px)}to{opacity:1;transform:none}}
}
`) }
for (const n of readdirSync(join(root, 'launcher/public/brand'))) rmSync(join(root, 'launcher/public/brand', n))
write('launcher/public/brand/ProjectVice.svg', mark(204, 166, 'pv').replaceAll('var(--fg, #f4f4f5)', '#f4f4f5').replaceAll('var(--accent, #e5263a)', '#e5263a') + '\n')
{ const f = 'launcher/src/shell.ts', t = read(f), i = t.indexOf('const brandMark = `'), j = t.indexOf('</svg>`', i) + 7; if (i < 0) throw new Error('brandMark'); write(f, t.slice(0, i) + 'const brandMark = `' + mark(36, 29, 'brand-mark').replace('aria-hidden="true"', 'aria-hidden="true" data-tauri-drag-region') + '`' + t.slice(j)) }
once('launcher/src/shell.ts', [['title="VODKA-RDNA, based on VODKA by skuza and VGLALALA"', 'title="ProjectVice"']])
cut('launcher/src/shell.ts', '<div class="rail-links">', '</header>', '<div class="pv-by" data-tauri-drag-region><strong data-tauri-drag-region>by zariusz</strong></div>\n      ')
write('launcher/src/shell.css', read('launcher/src/shell.css') + '\n.pv-by{display:flex;flex-direction:column;align-items:flex-end;gap:2px;font-size:12px;line-height:1.25;white-space:nowrap;color:var(--fg-muted)}\n.pv-by strong{color:var(--fg);font-weight:700}\n.pv-by .link-btn{font-size:12px;padding:0}\n')

// ---- no updater: it would put vodka-rdna back over this build
const S = 'launcher/src-tauri/src/'
once(S + 'main.rs', [
  ['async fn check_update() -> Reply<updater::UpdateInfo> {\n', 'async fn check_update() -> Reply<updater::UpdateInfo> {\n    own_builds_only()?;\n'],
  ['async fn previous_releases() -> Reply<Vec<updater::UpdateInfo>> {\n', 'async fn previous_releases() -> Reply<Vec<updater::UpdateInfo>> {\n    own_builds_only()?;\n'],
  [') -> Reply<updater::UpdateInfo> {\n    platform::authorize_update()?;\n    let state = state.inner().clone();', ') -> Reply<updater::UpdateInfo> {\n    own_builds_only()?;\n    platform::authorize_update()?;\n    let state = state.inner().clone();'],
  ['/// Community links the launcher may open.', '/// ProjectVice has no update server. The updater it inherits would install\n/// vodka-rdna over this build, so its commands are refused.\nfn own_builds_only() -> Reply<()> {\n    Err("ProjectVice has no automatic updates".into())\n}\n\n/// Community links the launcher may open.'],
])
once(S + 'platform/mod.rs', [['        update_mode: "automatic",', '        update_mode: "manual",']])
cut('launcher/src/updates.ts', "${state.boot.platform?.updateMode === 'manual' ? `", '` : `', "${state.boot.platform?.updateMode === 'manual' ? `\n      <p>${tx('ProjectVice by zariusz. GPL-3.0.')}</p>\n      <p>${tx('Built on vodka-rdna by VGLALALA, VODKA by skuza and LarpCity.')}</p>")
once('launcher/src/updates.ts', [["state.boot.platform?.updateMode === 'manual' ? t('Updates') :", "state.boot.platform?.updateMode === 'manual' ? t('About') :"]])

// ---- log name: only what is written and shown changes; categories and crash detection read the original line first
once(S + 'process/output.rs', [
  ['pub(super) fn read_lines(', `/// The program's name in launcher.log and the Console: \`larp_gpu::host\` is
/// written \`scarlettgrey_gpu::host\`. Module names and the \`larp:\` prefix only;
/// switches (\`LARP_...\`), file names and paths stay as they are.
fn log_name(text: &str) -> Cow<'_, str> {
    static NAME: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"(^|[\\s\\[(])(?:larp|vodka)((?:_[a-z0-9_]+)?(?:::[a-z0-9_:]*[a-z0-9_])?:(?:\\s|$))").unwrap()
    });
    NAME.replace_all(text, "\${1}scarlettgrey\${2}")
}

pub(super) fn read_lines(`],
  ['        let lines = plain_logs(lines);\n        for line in lines.iter() {', `        let lines = plain_logs(lines);
        let shown: Vec<Line> = lines
            .iter()
            .map(|line| Line {
                source: if line.source == "launcher" { "scarlettgrey" } else { line.source },
                text: log_name(&line.text).into_owned(),
            })
            .collect();
        for line in &shown {`],
  ['            .iter()\n            .map(|line| {\n                crate::diagnostics::LogEvent::new(line, self.status.kind, self.status.failed)\n            })', `            .iter()
            .zip(&shown)
            .map(|(line, shown)| {
                crate::diagnostics::LogEvent::new(line, self.status.kind, self.status.failed)
                    .shown_as(&shown.text)
            })`],
  ['"[launcher] {line}"', '"[scarlettgrey] {line}"'],
  ['    #[test]\n    fn incomplete_controls', `    #[test]
    fn log_name_changes_module_names_and_nothing_else() {
        for (from, to) in [
            ("Z  INFO larp_gpu::host: ready", "Z  INFO scarlettgrey_gpu::host: ready"),
            ("Z  INFO vodka::hooks: hook: x", "Z  INFO scarlettgrey::hooks: hook: x"),
            ("Z  INFO larp_gpu::list::thin: x", "Z  INFO scarlettgrey_gpu::list::thin: x"),
            ("larp: host GPU failure: x", "scarlettgrey: host GPU failure: x"),
        ] {
            assert_eq!(log_name(from), to);
        }
        for same in [r"C:\\larp\\data LARP_RT=off", "larp-image-2d.dll+0x1", r"D:\\vodka: x", "a larp thing"] {
            assert_eq!(log_name(same), same);
        }
    }

    #[test]
    fn incomplete_controls`],
])
once(S + 'diagnostics.rs', [
  ['    #[serde(flatten)]\n    line: &\'a Line,\n    category: Category,', "    source: &'static str,\n    text: &'a str,\n    category: Category,"],
  ['        Self {\n            line,\n            category,\n            level,\n        }\n    }\n', "        Self {\n            source: line.source,\n            text: &line.text,\n            category,\n            level,\n        }\n    }\n\n    /// The same event with the text the player sees (see `process::output`).\n    pub(crate) fn shown_as(mut self, text: &'a str) -> Self {\n        self.text = text;\n        self\n    }\n"],
])

// ---- names. Credits, links, the build stamps and VODKA's own shader release keep theirs.
for (const f of [...walk('launcher/src'), ...walk('launcher/src-tauri/src'), ...walk('launcher/tests'), 'launcher/index.html', 'launcher/src-tauri/tauri.conf.json'].filter(f => ['.ts', '.mjs', '.rs', '.html', '.json'].includes(extname(f)))) {
  const t0 = read(f); let t = t0.replace(/vodka-launcher\.exe/gi, 'ProjectVice-Launcher.exe').replace(/\bvodka\.exe\b/g, 'ProjectVice.exe').replaceAll('vodka-portable.txt', 'projectvice-portable.txt').replaceAll("'vodka-rdna is ", "'ProjectVice is ").replaceAll('. vodka-rdna is ', '. ProjectVice is ')
  t = t.split('\n').map(l => /^\s*\/\//.test(l) ? l : l.replace(/\bVODKA-RDNA\b/g, 'ProjectVice').replace(/(?<!OG )(?<!-)\bVODKA\b(?![-_](?:BUILD|CPU|SOURCE|TEST|Setup)| by skuza| itself \()/g, 'ProjectVice')).join('\n')
  if (t !== t0) write(f, t) }
once('launcher/src-tauri/tauri.conf.json', [['"app.vglalala.vodka-rdna"', '"app.zariusz.projectvice.rdna"']])
copyFileSync(join(here, 'ProjectVice.ico'), join(root, 'launcher/src-tauri/icons/icon.ico')); copyFileSync(join(here, 'logo.png'), join(root, 'launcher/src-tauri/icons/icon.png'))

// ---- our texts in the languages ProjectVice has
{ const texts = { 'ProjectVice by zariusz. GPL-3.0.': ['ProjectVice, autor: zariusz. GPL-3.0.', 'ProjectVice von zariusz. GPL-3.0.', 'ProjectVice от zariusz. GPL-3.0.'], 'Built on vodka-rdna by VGLALALA, VODKA by skuza and LarpCity.': ['Powstał na bazie vodka-rdna (VGLALALA), VODKI (skuza) i LarpCity.', 'Basiert auf vodka-rdna von VGLALALA, VODKA von skuza und LarpCity.', 'Создан на основе vodka-rdna (VGLALALA), VODKA (skuza) и LarpCity.'], About: ['O programie', 'Info', 'О программе'], 'Black & red': ['Czerń i czerwień', 'Schwarz und Rot', 'Чёрный и красный'] }
  for (const n of readdirSync(join(root, 'launcher/src/locales'))) { const f = 'launcher/src/locales/' + n; let t = read(f), i = ['pl.ts', 'de.ts', 'ru.ts'].indexOf(n), add = ''
    for (const [k, v] of Object.entries(texts)) if (!t.includes(`\n  ${JSON.stringify(k)}:`)) add += `  ${JSON.stringify(k)}: ${JSON.stringify(i < 0 ? k : v[i])},\n`
    write(f, t.replace(/\} satisfies Record<string, string>/, () => add + '} satisfies Record<string, string>')) } }
console.log('done')
