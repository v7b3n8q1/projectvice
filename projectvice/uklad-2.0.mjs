// Sixth step: back to ProjectVice 2.0's launcher layout (its own projectvice.css), with one preset section and the splash kept. Run once, after uklad3.mjs.
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
const L = process.argv[2] + '/launcher/src/', read = f => readFileSync(f, 'utf8').replaceAll('\r\n', '\n')
const once = (f, pairs) => { let t = read(L + f); for (const [a, b] of pairs) { const n = t.split(a).length - 1; if (n !== 1) throw new Error(`${f}: ${n} places for: ${a.slice(0, 80)}`); t = t.replace(a, () => b) } writeFileSync(L + f, t) }
once('shell.ts', [['        <span class="pv-title" data-tauri-drag-region>ProjectVice</span>\n', '']])
once('pages/settings.ts', [
  ['      <div id="vram-card" hidden></div>\n      <div class="settings-content" id="settings-content"></div>\n    </div>\n    <aside class="inspector">\n', '      <div class="settings-content" id="settings-content"></div>\n      <aside class="inspector">\n        <div id="vram-card" hidden></div>\n'],
  ['      </aside>\n    </div>\n  </div>`', '      </aside>\n    </div>\n    </div>\n  </div>`'],
])
once('pages/settings/rows.ts', [["return group('Console', fields(['console'])) +", "return fields(['console']) +"]])
{ const f = L + 'pages/settings/graphics-top.ts'; let t = read(f)
  const drop = (a, b) => { const i = t.indexOf(a), j = t.indexOf(b, i); if (i < 0 || j < 0) throw new Error('graphics-top: ' + a.slice(0, 60)); t = t.slice(0, i) + t.slice(j) }
  drop('  // What a preset sets, on its own tile', '  const hint = renderFitHint(fit)'); drop('  const facts = hardwareFacts()\n', '  return `<section'); drop('    ${facts.length ?', '    ${renderGraphicsLock()}')
  for (const [a, b] of [['${about(key => item.settings[key] ?? settingValue(key))}', ''], ["${current ? '' : about(key => key === 'upscaler_mode' ? displayChoice(key) : settingValue(key))}", ''], ['import { hardwareFacts, renderGraphicsLock }', 'import { renderGraphicsLock }'], ['<section class="pv-presets">', ''], ['    </div></section>`', '    </div>`']]) { if (t.split(a).length !== 2) throw new Error('graphics-top: ' + a); t = t.replace(a, () => b) }
  writeFileSync(f, t) }
{ const f = L + 'rdna-view.ts'; let t = read(f); const i = t.indexOf('/** The PC in short'), j = t.indexOf('/** ProjectVice has one set of presets', i); if (i < 0 || j < 0) throw new Error('facts'); writeFileSync(f, t.slice(0, i) + t.slice(j)) }
writeFileSync(L + 'projectvice.css', read(join(import.meta.dirname, 'projectvice.css')) + `
/* ---- this version's own: the notice while settings are locked, the version without a caption */
.pv-lock { display: flex; align-items: center; justify-content: space-between; gap: 14px; margin-bottom: 14px; padding: 8px 8px 8px 14px; border-radius: 9px; background: color-mix(in srgb, var(--warn) 9%, transparent); font-size: 14px; }
.pv-lock > span { display: flex; align-items: center; gap: 8px; }
.pv-lock svg { width: 16px; height: 16px; flex: none; color: var(--warn); }
`)
console.log('2.0 layout put in')
