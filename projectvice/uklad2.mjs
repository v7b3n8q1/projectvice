// Fourth step: icon rail, the play bar on top, settings categories down the side. Run once, after uklad.mjs.
import { readFileSync, writeFileSync } from 'node:fs'
const L = process.argv[2] + '/launcher/src/'
const read = f => readFileSync(L + f, 'utf8').replaceAll('\r\n', '\n')
const once = (f, pairs) => { let t = read(f); for (const [a, b] of pairs) { const n = t.split(a).length - 1; if (n !== 1) throw new Error(`${f}: ${n} places for: ${a.slice(0, 80)}`); t = t.replace(a, () => b) } writeFileSync(L + f, t) }
// The play bar comes before the pages in reading and Tab order, as it stands on screen.
once('shell.ts', [
  ['\n      ${actionbar()}\n', '\n'],
  ['      <div id="section-tabs" class="tabs" hidden></div>\n', '      ${actionbar()}\n      <div id="section-tabs" class="tabs" hidden></div>\n'],
  ['      <div class="titlebar" data-tauri-drag-region>\n', '      <div class="titlebar" data-tauri-drag-region>\n        <span class="pv-title" data-tauri-drag-region>ProjectVice</span>\n'],
])
// the category under the pointer has an icon-less list: search first, then categories, the profile last
writeFileSync(L + 'projectvice.css', read('projectvice.css') + `
/* ==== third layout: a rail of icons, the play bar on top, categories down the side */
:root { --rail: 92px; --inset: 22px; --side: clamp(220px, 24vw, 300px); }
.app-frame { grid-template-rows: 34px auto auto minmax(0, 1fr); }
.app-frame > .actionbar { grid-column: 2; grid-row: 2; }
.app-frame > .tabs { grid-column: 2; grid-row: 3; }
.app-frame > .canvas { grid-column: 2; grid-row: 4; }
.pv-title { margin-inline: calc(var(--rail) + 24px) auto; color: var(--fg-muted); font: 700 13px/34px Archivo, var(--font-sans); letter-spacing: 0.02em; }
.app-frame .titlebar { grid-column: 1 / -1; }
/* rail */
.app-frame .top, .app-frame .top.compact-links { padding: 18px 8px 14px; align-items: center; }
.app-frame .top .brand { align-items: center; margin: 0 0 24px; padding: 0; }
.app-frame .top .brand .brand-mark { width: 50px; height: 41px; }
.app-frame .top .brand b, .app-frame .top.compact-links .brand b { display: none; }
.app-frame .top .nav, .app-frame .top.compact-links .nav { width: 100%; gap: 6px; }
.app-frame .top .nv, .app-frame .top.compact-links .nv {
  position: relative;
  flex-direction: column;
  justify-content: center;
  gap: 6px;
  width: 100%;
  height: 62px;
  padding: 0 2px;
  border-radius: 12px;
  font: 600 12px/1.1 Archivo, var(--font-sans);
}
.app-frame .top .nv svg { width: 22px; height: 22px; }
.app-frame .top .nv-label { display: block; max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.app-frame .top .slab { border-radius: 12px; background: color-mix(in srgb, var(--accent) 20%, transparent); box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--accent) 45%, transparent); }
.app-frame .top .badge { position: absolute; inset: 6px 14px auto auto; margin: 0; }
.app-frame .pv-by { display: flex; align-items: center; width: 100%; padding: 12px 0 0; text-align: center; }
.app-frame .pv-by strong { font-size: 11px; font-weight: 600; color: var(--fg-muted); }
/* play bar */
.app-frame .actionbar { height: 76px; min-height: 76px; margin: 4px var(--inset) 0; padding-inline: 18px 14px; border-radius: 16px; background: linear-gradient(100deg, color-mix(in srgb, var(--accent) 16%, var(--panel)), var(--panel) 42%); box-shadow: inset 0 0 0 1px var(--border-strong); }
.actionbar .foot-status { order: -1; }
.actionbar .foot-status strong { font: 800 20px/1.2 Archivo, var(--font-sans); font-stretch: 106%; }
#topbar-launch, #launch-more { height: 48px; }
#topbar-launch { min-width: 190px; font-size: 19px; }
#launch-more svg { transform: none; }
#launch-menu { bottom: auto; top: 118px; inset-inline-end: calc(var(--inset) + 14px); }
/* pages with sections of their own (System, Saves) */
.app-frame > .tabs { padding: 10px var(--inset) 0; height: 50px; }
#canvas .canvas-inner { padding: 20px var(--inset) 26px; }
/* settings: categories, search and the profile in a column */
.settings-shell { display: grid; grid-template-columns: 186px minmax(0, 1fr); grid-template-rows: minmax(0, 1fr); }
.settings-shell > .tabs {
  display: flex;
  flex-direction: column;
  align-items: stretch;
  gap: 12px;
  height: auto;
  min-height: 0;
  padding: 18px 0 18px var(--inset);
  overflow: hidden auto;
  scrollbar-width: none;
}
.settings-shell .tabs .search-wrap { order: -1; width: auto; }
.settings-shell .tab-track { flex-direction: column; align-items: stretch; gap: 3px; height: auto; overflow: visible; }
.app-frame .settings-shell .tab { justify-content: flex-start; height: 38px; padding: 0 14px !important; border-radius: 9px; font-size: 15px; text-align: start; }
.app-frame .settings-shell .ul { inset: 0 0 auto; width: auto; height: var(--h, 38px); transform: translateY(var(--y, 0)); border-radius: 9px; background: var(--surface); box-shadow: inset 3px 0 0 var(--accent), inset 0 0 0 1px var(--border); }
.settings-shell .tabs .pf { width: 100%; max-width: none; justify-content: space-between; }
.settings-shell .settings-scroll { padding: 18px var(--inset) 24px 18px; }
#settings-profile-bar:popover-open { inset: auto auto 24px calc(var(--rail) + var(--inset)); }
#canvas[data-screen='Settings'] .notice { margin: 10px var(--inset) 0; }
@media (max-width: 1080px) { .settings-shell { grid-template-columns: 166px minmax(0, 1fr); } }
@media (max-width: 940px) {
  :root { --rail: 78px; --inset: 14px; }
  .app-frame .top .nv { height: 56px; }
  .settings-shell { grid-template-columns: 146px minmax(0, 1fr); }
  .actionbar .key-hints { display: none; }
}
`)
console.log('third layout put in')
