// Fifth step: the play bar at the bottom again, the version alone, settings as tiles in two columns. Run once, after uklad2.mjs.
import { readFileSync, writeFileSync } from 'node:fs'
const L = process.argv[2] + '/launcher/src/', C = process.argv[2] + '/crates/larp-overlay/src/perf/'
const read = f => readFileSync(f, 'utf8').replaceAll('\r\n', '\n')
const once = (f, pairs, base = L) => { let t = read(base + f); for (const [a, b] of pairs) { const n = t.split(a).length - 1; if (n !== 1) throw new Error(`${f}: ${n} places for: ${a.slice(0, 80)}`); t = t.replace(a, () => b) } writeFileSync(base + f, t) }
once('shell.ts', [['      ${actionbar()}\n      <div id="section-tabs"', '      <div id="section-tabs"'], ['      </main>\n', '      </main>\n      ${actionbar()}\n']])
// the authors stay a click away, on the version
once('updates.ts', [
  ["state.boot.platform?.updateMode === 'manual' ? t('About') :", "state.boot.platform?.updateMode === 'manual' ? '' :"],
  ['<span class="rail-update-label">${esc(label)}</span>`', '${label ? `<span class="rail-update-label">${esc(label)}</span>` : \'\'}`'],
  ['rail.title = `ProjectVice v${version} · ${label}`', "rail.title = ['ProjectVice v' + version, label].filter(Boolean).join(' · ')"],
])
{ let t = read(L + 'pages/settings.ts'); const vram = '        <div id="vram-card" hidden></div>\n', open = '      <aside class="inspector">\n'
  for (const s of [vram, open, '      <div class="settings-content" id="settings-content"></div>\n']) if (t.split(s).length !== 2) throw new Error('settings: ' + s)
  t = t.replace(vram, '').replace('      <div class="settings-content" id="settings-content"></div>\n', '      <div id="vram-card" hidden></div>\n      <div class="settings-content" id="settings-content"></div>\n    </div>\n').replace(open, '    <aside class="inspector">\n')
  const i = t.indexOf('</aside>', t.indexOf('class="inspector"')), j = t.indexOf('</div>', i); if (i < 0 || j < 0 || t.slice(i + 8, j).trim()) throw new Error('aside'); t = t.slice(0, i + 8) + t.slice(j + 6)
  writeFileSync(L + 'pages/settings.ts', t) }
writeFileSync(L + 'projectvice.css', read(L + 'projectvice.css') + `
/* ==== fourth layout: the play bar below, settings as tiles in two columns, the description in a dock */
.app-frame { grid-template-rows: 34px auto minmax(0, 1fr) auto; }
.app-frame > .tabs { grid-row: 2; }
.app-frame > .canvas { grid-row: 3; }
.app-frame > .actionbar { grid-row: 4; }
.app-frame .actionbar { height: 70px; min-height: 70px; margin: 0 var(--inset) 14px; }
.actionbar .rail-update-btn { order: 0; min-width: 0; padding-inline: 12px; }
.actionbar .rail-update-ver { color: var(--fg-muted); font: 600 13px/1 Archivo, var(--font-sans); }
#launch-menu { top: auto; bottom: 90px; }
#launch-more svg { transform: rotate(180deg); }
.settings-shell { grid-template-columns: 176px minmax(0, 1fr); }
.settings-shell .settings-scroll { padding: 4px var(--inset) 0 18px; mask-image: none; }
/* presets: the PC beside the headline, five short tiles */
.pv-presets { display: grid; grid-template-columns: minmax(0, 1fr) auto; align-items: center; gap: 0 14px; margin-bottom: 14px; padding: 16px 16px 14px; }
.pv-presets .verdict { margin: 0; }
.pv-presets .verdict h1 { font-size: 19px; line-height: 1.25; }
.pv-facts { margin: 0; justify-content: flex-end; }
.pv-presets .pv-lock, .pv-presets .looks { grid-column: 1 / -1; margin-top: 14px; margin-bottom: 0; }
.app-frame .pv-presets .looks { grid-template-columns: repeat(5, minmax(0, 1fr)); }
.pv-presets .looks .look, .pv-presets .looks .look.custom { min-height: 88px; padding-block: 11px; }
/* tiles */
#canvas .settings-layout { display: block; columns: 2; column-gap: 14px; }
#vram-card { margin-bottom: 14px; break-inside: avoid; }
#settings-content .settings-group > * { break-inside: avoid; }
#settings-content .settings-group > .adv-section, #settings-content .settings-group > .flat-rows { margin-bottom: 14px; padding: 12px 6px 6px; border-radius: 14px; }
#settings-content .settings-group > .adv-section > .adv-section-title { padding: 0 12px 6px !important; color: var(--fg); font-size: 15px; font-weight: 800; }
#settings-content .setting-row { gap: 12px; padding-inline: 12px 8px; }
#settings-content .setting-label { font-size: 15px; }
#settings-content .picker { width: 178px; }
#settings-content .slider-input { width: 108px; }
/* what the row under the pointer does: a dock over the end of the page */
.inspector {
  position: sticky;
  top: auto;
  bottom: 0;
  z-index: 3;
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  align-items: center;
  gap: 4px 18px;
  margin: 2px 0 0;
  padding: 0 0 12px;
  background: linear-gradient(transparent, var(--page) 14px);
}
#row-info { display: grid; grid-template-columns: minmax(130px, 210px) minmax(0, 1fr); gap: 2px 20px; align-items: start; max-height: 104px; padding: 12px 16px; overflow: auto; scrollbar-width: thin; background: var(--surface); }
#row-info > * { grid-column: 2; margin: 0; }
#row-info > h2 { grid-column: 1; grid-row: 1 / span 6; font-size: 16px; }
#row-info p { font-size: 14px; line-height: 19px; }
#row-info .costs { display: flex; flex-wrap: wrap; gap: 2px 18px; margin-top: 4px; }
#row-info .costs > div { display: flex; gap: 6px; padding: 0; border: 0; font-size: 13px; }
.inspector .settings-tools { display: flex; flex-direction: column; align-items: stretch; gap: 6px; margin: 0; }
#inspector-notes, #next-launch { grid-column: 1 / -1; margin: 0; }
#inspector-notes:empty, #next-launch[hidden] { display: none; }
.pv-has-one #canvas .settings-layout { columns: 1; }
@media (max-width: 1040px) { #canvas .settings-layout { columns: 1; } .app-frame .pv-presets .looks { grid-template-columns: repeat(3, minmax(0, 1fr)); } }
`)
// ---- the counter in the launcher's headline type: Archivo, extra bold and a little wide
once('layout.rs', [
  ['pub(super) const VALUE: TextStyle = TextStyle::new(Face::SemiBold, 13.5);', 'pub(super) const VALUE: TextStyle = TextStyle::new(Face::Heading, 13.0);'],
  ['pub(super) const TITLE: TextStyle = TextStyle::new(Face::Bold, 15.0);', 'pub(super) const TITLE: TextStyle = TextStyle::new(Face::Heading, 15.0);'],
  ['pub(super) const CELL: TextStyle = TextStyle::new(Face::Bold, 17.0);', 'pub(super) const CELL: TextStyle = TextStyle::new(Face::Heading, 17.0);'],
  ['pub(super) const CELL_MAIN: TextStyle = TextStyle::new(Face::Bold, 30.0);', 'pub(super) const CELL_MAIN: TextStyle = TextStyle::new(Face::Heading, 32.0);'],
  ['pub(super) const CELL_LABEL: TextStyle = TextStyle::new(Face::Regular, 12.0);', 'pub(super) const CELL_LABEL: TextStyle = TextStyle::new(Face::SemiBold, 11.5);'],
  ['pub(super) const LABEL: TextStyle = TextStyle::new(Face::Regular, 13.5);', 'pub(super) const LABEL: TextStyle = TextStyle::new(Face::SemiBold, 13.0);'],
], C)
once('draw.rs', [
  ['    let units = TextStyle::new(Face::Bold, 14.0);\n    let number = TextStyle::new(Face::Bold, 22.0);\n    let label = TextStyle::new(Face::Bold, 13.5);', '    let units = TextStyle::new(Face::Heading, 14.0);\n    let number = TextStyle::new(Face::Heading, 21.0);\n    let label = TextStyle::new(Face::SemiBold, 13.0);'],
  ['TextStyle::new(Face::Bold, 46.0)', 'TextStyle::new(Face::Heading, 46.0)'],
  ['    let style = TextStyle::new(Face::Bold, 16.0);\n    let mut x = r.x;', '    let style = TextStyle::new(Face::Heading, 16.0);\n    let mut x = r.x;'],
], C)
console.log('fourth layout and the counter type put in')
