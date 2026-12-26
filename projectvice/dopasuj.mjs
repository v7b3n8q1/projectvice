// Second step after przerob.mjs, znak.mjs and wyglad.mjs; can be run again.
import { readFileSync, writeFileSync, readdirSync, statSync } from 'node:fs'
import { join } from 'node:path'
const L = process.argv[2] + '/launcher/'
const edit = (f, fn) => { const t = readFileSync(L + f, 'utf8'), n = fn(t); if (n !== t) writeFileSync(L + f, n) }
const walk = d => readdirSync(L + d).flatMap(n => statSync(join(L + d, n)).isDirectory() ? (['target', 'node_modules', 'gen'].includes(n) ? [] : walk(`${d}/${n}`)) : [`${d}/${n}`])
// file names inside regular expressions
for (const f of [...walk('src'), ...walk('tests')].filter(f => /\.(ts|mjs)$/.test(f))) edit(f, t => t.replaceAll('vodka\\.exe', 'ProjectVice\\.exe').replaceAll('vodka-launcher\\.exe', 'ProjectVice-Launcher\\.exe'))
// one shade darker: white text on it has the contrast the launcher's own test asks for
for (const f of [...walk('src'), ...walk('public'), 'index.html'].filter(f => /\.(ts|css|svg|html)$/.test(f))) edit(f, t => t.replaceAll('#e5263a', '#e42539'))
// VODKA and VODKA-RDNA texts became one: the first translation stays
const own = { 'Black & red': { ar: 'أسود وأحمر', es: 'Negro y rojo', fr: 'Noir et rouge', it: 'Nero e rosso', ja: 'ブラック＆レッド', ko: '블랙 & 레드', 'pt-BR': 'Preto e vermelho', tr: 'Siyah ve kırmızı', 'zh-CN': '黑与红', 'zh-TW': '黑與紅' },
  About: { ar: 'حول', es: 'Acerca de', fr: 'À propos', it: 'Informazioni', ja: '情報', ko: '정보', 'pt-BR': 'Sobre', tr: 'Hakkında', 'zh-CN': '关于', 'zh-TW': '關於' } }
for (const n of readdirSync(L + 'src/locales').filter(n => n.endsWith('.ts'))) edit('src/locales/' + n, t => { const seen = new Map(), out = []
  for (const line of t.split('\n')) { const m = /^  ("(?:[^"\\]|\\.)*"): (.*?),?$/.exec(line); if (!m) { out.push(line); continue }
    if (!seen.has(m[1])) { seen.set(m[1], out.length); out.push(line) }
    else if (JSON.stringify(JSON.parse(m[1])) !== m[2]) { const i = seen.get(m[1]); if (out[i] === `  ${m[1]}: ${m[1]},`) out[i] = line } }
  return out.join('\n') .replace(/^  "(Black & red|About)": "\1",$/gm, (l, k) => own[k][n.slice(0, -3)] ? `  ${JSON.stringify(k)}: ${JSON.stringify(own[k][n.slice(0, -3)])},` : l) })
edit('src-tauri/src/diagnostics.rs', t => t.replace('            let line = event.line;\n            let text = if line.text.len() > MAX_LINE_BYTES {\n                "[oversized line omitted]"\n            } else {\n                &line.text\n            };\n            lines.push_back(format!("[{}] {text}", line.source));', '            let text = if event.text.len() > MAX_LINE_BYTES {\n                "[oversized line omitted]"\n            } else {\n                event.text\n            };\n            lines.push_back(format!("[{}] {text}", event.source));'))
// there are no releases to point to: the menu names the authors instead
edit('tests/platform-ui.test.mjs', t => t.replace('/vodka-linux-x86_64\\.tar\\.gz[^]*data-link="releases"/', '/by zariusz[^]*VGLALALA[^]*skuza/'))
console.log('adjusted')
// the log pack for a report carries the log name
edit('src-tauri/src/report.rs', t => t.replace('"vodka-rdna launcher {} (build {})\\n"', '"scarlettgrey launcher {} (build {})\\n"').replace('format!("vodka-rdna-logs-{stamp}.zip")', 'format!("scarlettgrey-logs-{stamp}.zip")'))
// the engine is not rebuilt: its own start-up errors still say VODKA. Fault modules are compared in lower case.
edit('src-tauri/src/process/evidence.rs', t => t.replace('"Error: ProjectVice requires Direct3D 12', '"Error: VODKA requires Direct3D 12').replace('"Error: ProjectVice could not initialize Direct3D 12', '"Error: VODKA could not initialize Direct3D 12'))
edit('src-tauri/src/process/tests_evidence.rs', t => t.replace('"Error: ProjectVice could not initialize Direct3D 12 (0x80004005)', '"Error: VODKA could not initialize Direct3D 12 (0x80004005)').replace('"Error: ProjectVice requires Direct3D 12 enhanced barriers (0x887A0004)', '"Error: VODKA requires Direct3D 12 enhanced barriers (0x887A0004)'))
edit('src-tauri/src/process/crash.rs', t => t.replace('(None, Some("ProjectVice.exe"))', '(None, Some("projectvice.exe"))'))
edit('src-tauri/src/process/tests_evidence.rs', t => t.replace('illegal instruction (0xC000001D) at ProjectVice.exe+', 'illegal instruction (0xC000001D) at projectvice.exe+'))
