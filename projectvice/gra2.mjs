// After gra.mjs and gra-testy.mjs: the full panel's rate in the strip's type, our name for screenshots, sizes in larp-gpu's tests. Run once.
import { readFileSync, writeFileSync } from 'node:fs'
const C = process.argv[2] + '/crates/'
const once = (f, pairs) => { let t = readFileSync(C + f, 'utf8').replaceAll('\r\n', '\n'); for (const [a, b] of pairs) { const n = t.split(a).length - 1; if (n !== 1) throw new Error(`${f}: ${n} places for: ${a.slice(0, 90)}`); t = t.replace(a, () => b) } writeFileSync(C + f, t) }
once('larp-overlay/src/perf/draw.rs', [
  ['    let units = TextStyle::new(Face::ItalicBold, 16.0);', '    let units = TextStyle::new(Face::Bold, 14.0);'],
  ['TextStyle::new(Face::ItalicBlack, 50.0)', 'TextStyle::new(Face::Bold, 46.0)'],
  ['        left(c, x, r.y + 8.5, "FPS", units, t.muted);', '        left(c, x, r.y + 8.5, "FPS", units, t.accent);'],
  ['        left(c, x, r.bottom() - 10.0, "FPS", units, t.muted);', '        left(c, x, r.bottom() - 10.0, "FPS", units, t.accent);'],
])
once('larp-hle/src/modules/display.rs', [['"VODKA Screenshots"', '"ProjectVice Screenshots"']])
