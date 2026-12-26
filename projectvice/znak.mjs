// The preset buttons' art and the small brand icon: our mark in place of VODKA's. Run after port.mjs and teksty.mjs.
import { readFileSync, writeFileSync } from 'node:fs'
const src = process.argv[2] + '/launcher/src/'
const white = [[38, 56], [92, 56], [127, 156], [110, 206], [99, 206]], red = [[117, 206], [169, 56], [226, 56], [213, 82], [181, 82], [174, 101], [204, 101], [191, 127], [165, 127], [158, 146], [182, 146], [152, 206]]
const k = 1.6, at = ([x, y]) => `${+(x * k + 561).toFixed(1)} ${+(y * k + 528).toFixed(1)}`, d = s => 'M' + s.map(at).join('L') + 'Z'
{ const f = src + 'pages/settings/graphics-top.ts'; let t = readFileSync(f, 'utf8'); t = t.replace(/const letter = '[^']+'/, `const letter = '${d(white)}${d(red)}'`); writeFileSync(f, t) }
{ const f = src + 'controls.ts'; let t = readFileSync(f, 'utf8'); const i = t.indexOf('  brand: `<svg'), j = t.indexOf('`,', i) + 2; if (i < 0) throw new Error('brand')
  const p = s => 'M' + s.map(q => q.join(' ')).join('L') + 'Z'
  t = t.slice(0, i) + '  brand: `<svg viewBox="30 48 204 166" aria-hidden="true"><path fill="var(--fg, #f4f4f5)" d="' + p(white) + '"/><path fill="var(--accent, #e5263a)" d="' + p(red) + '"/></svg>`,' + t.slice(j); writeFileSync(f, t) }
console.log('mark put in')
