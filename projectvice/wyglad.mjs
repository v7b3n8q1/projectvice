// ProjectVice's own look. Run after znak.mjs; can be run again after a change to projectvice.css.
import { readFileSync, writeFileSync, copyFileSync } from 'node:fs'
import { join } from 'node:path'
const src = process.argv[2] + '/launcher/src/'
const edit = (f, pairs) => { let t = readFileSync(src + f, 'utf8').replaceAll('\r\n', '\n'); for (const [a, b] of pairs) { if (t.includes(b)) continue; if (t.split(a).length !== 2) throw new Error(`${f}: ${a.slice(0, 80)}`); t = t.replace(a, () => b) } writeFileSync(src + f, t) }
copyFileSync(join(import.meta.dirname, 'projectvice.css'), src + 'projectvice.css')
edit('main.ts', [["import './brand-dawn.css'\n", "import './brand-dawn.css'\nimport './projectvice.css'\n"]])
edit('shell.ts', [
  ['aria-selected="${id === primaryTab()}">${tx(id)}\n', 'aria-selected="${id === primaryTab()}" title="${tx(id)}">${pages[id].icon}<span class="nv-label">${tx(id)}</span>\n'],
  ["    mark.style.setProperty('--w', (selected ? selected.offsetWidth : 0) + 'px')\n", "    mark.style.setProperty('--w', (selected ? selected.offsetWidth : 0) + 'px')\n    mark.style.setProperty('--y', (selected ? selected.offsetTop : 0) + 'px')\n    mark.style.setProperty('--h', (selected ? selected.offsetHeight : 0) + 'px')\n"],
])
edit('pages/settings/graphics-top.ts', [
  ["const art = (id: string) => `<canvas width=\"264\" height=\"264\" data-art=\"${id}\" aria-hidden=\"true\"></canvas>`",
   "const levels = ['max-fps', 'performance', 'balanced', 'quality']\n  const meter = (id: string) => `<div class=\"lvl\" aria-hidden=\"true\">${levels.map((_, i) => `<i${i <= levels.indexOf(id) ? ' class=\"on\"' : ''}></i>`).join('')}</div>`"],
  ['>${art(item.id)}<span>${tx(item.label)}</span></button>`', '><span>${tx(item.label)}</span>${meter(item.id)}</button>`'],
])
// the meter replaces the drawn letter
{ const f = src + 'pages/settings/graphics-top.ts'; let t = readFileSync(f, 'utf8'); const i = t.indexOf('// The logo, coarser or finer'), j = t.indexOf('export function drawGraphicsTop'); if (i > 0) { t = t.slice(0, i) + t.slice(j); t = t.replace('  if (show) drawArt()\n', ''); writeFileSync(f, t) } }
// a page comes in with a short rise; the animation is over and gone afterwards
{ const f = src + 'shell.ts'; let t = readFileSync(f, 'utf8'); if (!t.includes('function pageIn')) { t = t.replace('export function positionMarks(): void {', `let shownPage = ''
function pageIn(): void {
  const page = state.tab + '/' + state.settingsTab + '/' + state.subTab
  if (page === shownPage) return
  const first = !shownPage
  shownPage = page
  if (first || window.matchMedia?.('(prefers-reduced-motion: reduce)').matches) return
  el('pane')?.animate([{ opacity: 0, transform: 'translateY(10px)' }, { opacity: 1, transform: 'none' }], { duration: 190, easing: 'cubic-bezier(0.2, 0.8, 0.2, 1)' })
}

export function positionMarks(): void {
  pageIn()`); writeFileSync(f, t) } }
console.log('look put in')
