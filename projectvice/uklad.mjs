// Third step: one preset section, a calmer layout, a longer splash with a progress bar. Run once, after dopasuj.mjs.
import { readFileSync, writeFileSync, readdirSync } from 'node:fs'
const L = process.argv[2] + '/launcher/'
const read = f => readFileSync(L + f, 'utf8').replaceAll('\r\n', '\n'), write = (f, t) => writeFileSync(L + f, t)
const once = (f, pairs) => { let t = read(f); for (const [a, b] of pairs) { const n = t.split(a).length - 1; if (n !== 1) throw new Error(`${f}: ${n} places for: ${a.slice(0, 80)}`); t = t.replace(a, () => b) } write(f, t) }
const cut = (f, a, b, put) => { const t = read(f), i = t.indexOf(a), j = t.indexOf(b, i); if (i < 0 || j < 0) throw new Error(`${f}: no block ${a}`); write(f, t.slice(0, i) + put + t.slice(j)) }

// ---- one preset section
once('src/pages/settings/graphics-top.ts', [
  ["import { renderFitHint } from '../../vram-fit'\n", "import { hardwareFacts, renderGraphicsLock } from '../../rdna-view'\nimport { renderFitHint } from '../../vram-fit'\n"],
  ["  const hint = renderFitHint(fit) +", `  // What a preset sets, on its own tile: the player need not try each to see.
  const about = (value: (key: string) => string) => \`<small>\${esc(\`FSR \${formatChoiceLabel(value('upscaler_mode'))}\`.replace('FSR', value('upscaler') === 'dlss' ? 'DLSS' : 'FSR'))}
    <br>\${tx('Distance {0} · crowds {1}', formatSliderReadout('draw_scale', value('draw_scale')).text, formatSliderReadout('crowd_density', value('crowd_density')).text)}</small>\`
  const hint = renderFitHint(fit) +`],
  ["  return `<div class=\"verdict\"><h1>${esc(verdict(fit, current && t(current.label)))}</h1>${hint}</div>\n    <div class=\"looks\"", "  const facts = hardwareFacts()\n  return `<section class=\"pv-presets\"><div class=\"verdict\"><h1>${esc(verdict(fit, current && t(current.label)))}</h1>${hint}</div>\n    ${facts.length ? `<ul class=\"pv-facts\">${facts.map(fact => `<li>${esc(fact)}</li>`).join('')}</ul>` : ''}\n    ${renderGraphicsLock()}\n    <div class=\"looks\""],
  ["<span>${tx(item.label)}</span>${meter(item.id)}</button>`", "<span>${tx(item.label)}</span>${about(key => item.settings[key] ?? settingValue(key))}${meter(item.id)}</button>`"],
  ['><span>${tx(\'Custom\')}</span></span>\n    </div>`', '><span>${tx(\'Custom\')}</span>${current ? \'\' : about(key => key === \'upscaler_mode\' ? displayChoice(key) : settingValue(key))}</span>\n    </div></section>`'],
])
cut('src/rdna-view.ts', '/** The tier cards with Override', '/** The Play page\'s notice', `/** The PC in short, for the head of the preset section. */
export function hardwareFacts(): string[] {
  const hw = state.hardware
  const gb = (bytes?: number | null) => bytes ? Math.round(bytes / 2 ** 30) : null
  return [
    gb(hw?.vramBytes) != null ? \`\${gb(hw?.vramBytes)} GB VRAM\` : '',
    gb(hw?.ramBytes) != null ? \`\${gb(hw?.ramBytes)} GB RAM\` : '',
    hw?.amdDriver ? \`Adrenalin \${hw.amdDriver}\` : '',
  ].filter(Boolean)
}

/** ProjectVice has one set of presets. vodka-rdna's hardware tiers are not shown as a second one; while a
 *  configuration still holds the graphics rows to its tier, this says so and offers to unlock them. */
export function renderGraphicsLock(): string {
  if (!tiers().length || state.config.launch.graphicsOverride) return ''
  const pending = presetUi.applying || state.hardwarePending || !state.settingsLoaded
  return \`<div class="pv-lock" role="note"><span>\${icons.warn}\${tx('Graphics settings are locked to what suits your PC.')}</span>
    <button type="button" class="btn sm" data-action="graphics-override"\${pending ? ' disabled' : ''}>\${tx('Unlock settings')}</button></div>\`
}

`)
{ // helpers only the tier cards used
  let t = read('src/rdna-view.ts'); for (const [a, b] of [['function maxRank(): number {', 'export function activeTierId'], ['function summary(tier: TierSpec): string {', '/** The PC in short']]) { const i = t.indexOf(a), j = t.indexOf(b, i); if (i < 0 || j < 0) throw new Error(a); t = t.slice(0, i) + t.slice(j) } write('src/rdna-view.ts', t) }
once('src/pages/settings/rows.ts', [
  ['renderCustomEnv, renderHardwarePresets, renderNeuralModel', 'renderCustomEnv, renderNeuralModel'],
  ["      case 'graphicsPreset': return renderHardwarePresets()\n", "      case 'graphicsPreset': return ''\n"],
  ["return renderHardwarePresets() + fields(['console']) +", "return group('Console', fields(['console'])) +"],
])

// ---- splash: at least 2.6 s, the bar full only once the launcher is ready
once('src/shell.ts', [
  ["  const cleanup = () => splash.remove()\n  splash.addEventListener('transitionend', cleanup, { once: true })\n  window.setTimeout(cleanup, 240)", "  // The bar fills, then the splash fades (projectvice.css). Not on transitionend: the bar's own would come first.\n  window.setTimeout(() => splash.remove(), 520)"],
  ["  // Dissolve as soon as Dawn's 483ms animation completes (no extra hold).\n  const remaining = Math.max(0, 490 -", "  const remaining = Math.max(0, 2600 -"],
  ['function scheduleSplashDismiss(): void {', "/** What the launcher is doing, under the splash's bar. */\nfunction splashStatus(text: string): void {\n  const status = el('boot-splash-status')\n  if (status) status.textContent = text\n}\n\nfunction scheduleSplashDismiss(): void {"],
])
{ let t = read('src/shell.ts'); const i = t.lastIndexOf('  playBrandIntro,\n'); t = t.slice(0, i) + '  splashStatus,\n' + t.slice(i); write('src/shell.ts', t) }
once('src/main.ts', [
  ['  playBrandIntro,\n', '  playBrandIntro,\n  splashStatus,\n'],
  [".catch(() => setLanguage('en', null))\n  if (state.boot.platform?.importPath) {", ".catch(() => setLanguage('en', null))\n  splashStatus(t('Loading settings…'))\n  if (state.boot.platform?.importPath) {"],
  ['  const hardware = detectHardware().catch(error => setNotice(error, true))\n', "  splashStatus(t('Checking your graphics card…'))\n  const hardware = detectHardware().catch(error => setNotice(error, true))\n  void hardware.then(() => splashStatus(t('Starting…')))\n"],
])
once('index.html', [['      <span class="boot-splash-word">ProjectVice</span>\n', '      <span class="boot-splash-word">ProjectVice</span>\n      <div class="boot-splash-bar"><i></i></div>\n      <div class="boot-splash-foot"><span id="boot-splash-status"></span><b class="boot-splash-pct"></b></div>\n']])
write('public/boot-splash.css', read('public/boot-splash.css') + `
/* The bar runs to 96% on its own; the last part waits for the launcher (.is-leaving). */
@property --boot {
  syntax: '<integer>';
  inherits: true;
  initial-value: 0;
}
.boot-splash-word { font-style: normal; letter-spacing: 0; }
.boot-splash-bar {
  width: min(340px, 60vw);
  height: 4px;
  margin-top: 26px;
  border-radius: 2px;
  background: var(--border, #29292e);
  overflow: hidden;
}
.boot-splash-bar i {
  display: block;
  height: 100%;
  width: calc(var(--boot) * 1%);
  border-radius: 2px;
  background: var(--accent, #e42539);
  box-shadow: 0 0 14px var(--accent, #e42539);
}
.boot-splash-foot {
  display: flex;
  justify-content: space-between;
  width: min(340px, 60vw);
  min-height: 18px;
  margin-top: -6px;
  color: var(--fg-muted, #a6a6ae);
  font: 500 13px/18px Archivo, system-ui, sans-serif;
}
.boot-splash-pct { font-weight: 700; font-variant-numeric: tabular-nums; }
.boot-splash-pct::after { counter-reset: boot var(--boot); content: counter(boot) '%'; }
@media (prefers-reduced-motion: no-preference) {
  .boot-splash.is-playing { animation: boot-run 2600ms cubic-bezier(0.3, 0.1, 0.3, 1) forwards; }
  @keyframes boot-run { 0% { --boot: 0; } 35% { --boot: 38; } 60% { --boot: 64; } 100% { --boot: 96; } }
}
`)
{ let t = read('src/brand-dawn.css'); const a = t.indexOf('.boot-splash.is-leaving {'), b = t.indexOf('@media (prefers-reduced-motion: reduce)'); if (a < 0 || b < 0) throw new Error('leaving')
  write('src/brand-dawn.css', t.slice(0, a) + `.boot-splash.is-leaving {
  --boot: 100;
  animation: boot-fill 200ms ease-out, boot-out 260ms 240ms cubic-bezier(0.2, 0.8, 0.2, 1) forwards;
  pointer-events: none;
}
@keyframes boot-fill { from { --boot: 96; } to { --boot: 100; } }
@keyframes boot-out { to { opacity: 0; } }
` + t.slice(b)) }

// ---- texts
{ const texts = {
    'Distance {0} · crowds {1}': ['Zasięg {0} · tłum {1}', 'Sichtweite {0} · Menschen {1}', 'Дальность {0} · толпа {1}'],
    'Graphics settings are locked to what suits your PC.': ['Ustawienia grafiki są zablokowane na wartościach dobranych do Twojego komputera.', 'Die Grafikeinstellungen sind auf Werte für deinen PC gesperrt.', 'Настройки графики закреплены под ваш компьютер.'],
    'Unlock settings': ['Odblokuj ustawienia', 'Einstellungen entsperren', 'Разблокировать настройки'],
    'Loading settings…': ['Wczytywanie ustawień…', 'Einstellungen werden geladen…', 'Загрузка настроек…'],
    'Checking your graphics card…': ['Sprawdzanie karty graficznej…', 'Grafikkarte wird geprüft…', 'Проверка видеокарты…'],
  }
  const pl = {
    'Override enabled': 'Ustawienia odblokowane',
    'Force-enable Graphics Override?': 'Odblokować ustawienia grafiki?',
    'Force Enable Override': 'Odblokuj',
    'Are you sure you want to force-unlock graphics presets and individual settings?': 'Czy na pewno chcesz odblokować presety i pojedyncze ustawienia grafiki?',
    'Warning: Forcing higher quality settings than your VRAM/RAM supports or modifying locked graphics parameters has a high probability of causing out-of-memory crashes, GPU driver resets (0x887A0006), black textures, or severe stuttering.': 'Uwaga: ustawienia wyższe, niż pozwala pamięć karty i RAM, mogą powodować awarie z braku pamięci, reset sterownika karty (0x887A0006), czarne tekstury albo mocne przycięcia.',
    'Note: Override does not bypass the minimum AMD Adrenalin driver version requirement ({0}+).': 'Odblokowanie nie znosi wymagania sterownika AMD Adrenalin {0} lub nowszego.',
  }
  for (const n of readdirSync(L + 'src/locales').filter(n => n.endsWith('.ts'))) { let t = read('src/locales/' + n), add = ''; const i = ['pl.ts', 'de.ts', 'ru.ts'].indexOf(n)
    for (const [k, v] of Object.entries(texts)) if (!t.includes(`\n  ${JSON.stringify(k)}:`)) add += `  ${JSON.stringify(k)}: ${JSON.stringify(i < 0 ? k : v[i])},\n`
    if (n === 'pl.ts') for (const [k, v] of Object.entries(pl)) { const l = `  ${JSON.stringify(k)}: ${JSON.stringify(k)},`; if (!t.includes(l)) throw new Error('pl: ' + k.slice(0, 40)); t = t.replace(l, () => `  ${JSON.stringify(k)}: ${JSON.stringify(v)},`) }
    write('src/locales/' + n, t.replace(/\} satisfies Record<string, string>/, () => add + '} satisfies Record<string, string>')) } }

// ---- layout
write('src/projectvice.css', read('src/projectvice.css') + `
/* ==== second layout: one preset card, groups as cards, a floating play bar */
.pv-presets {
  margin-bottom: 18px;
  padding: 20px 20px 18px;
  border-radius: 14px;
  background: linear-gradient(135deg, color-mix(in srgb, var(--accent) 9%, var(--panel)), var(--panel) 46%);
  box-shadow: inset 0 0 0 1px var(--border);
}
.pv-presets .verdict { margin-bottom: 10px; }
.pv-facts { display: flex; flex-wrap: wrap; gap: 6px; margin: 0 0 16px; padding: 0; list-style: none; }
.pv-facts li { padding: 3px 10px; border-radius: 999px; background: color-mix(in srgb, var(--fg) 6%, transparent); color: var(--fg-muted); font-size: 12.5px; font-weight: 600; }
.pv-lock { display: flex; align-items: center; justify-content: space-between; gap: 14px; margin-bottom: 14px; padding: 8px 8px 8px 14px; border-radius: 9px; background: color-mix(in srgb, var(--warn) 9%, transparent); font-size: 14px; }
.pv-lock > span { display: flex; align-items: center; gap: 8px; }
.pv-lock svg { width: 16px; height: 16px; flex: none; color: var(--warn); }
.pv-presets .looks { margin-bottom: 0; }
.pv-presets .looks .look, .pv-presets .looks .look.custom { min-height: 104px; gap: 8px; background: color-mix(in srgb, var(--page) 55%, var(--panel)); }
.pv-presets .looks .look.custom:not([aria-checked='true']) { background: none; }
.look small { flex: 1; color: var(--fg-muted); font: 500 12.5px/1.4 var(--font-sans); text-align: start; }
.look[aria-checked='true'] small { color: color-mix(in srgb, var(--fg) 82%, transparent); }
#settings-content .settings-group > .adv-section,
#settings-content .settings-group > .flat-rows {
  margin-bottom: 12px;
  padding: 14px 8px 8px;
  border-radius: 12px;
  background: color-mix(in srgb, var(--panel) 60%, transparent);
  box-shadow: inset 0 0 0 1px var(--border);
}
#settings-content .settings-group > .adv-section > .adv-section-title { padding: 0 14px 6px !important; font-size: 13px; color: var(--fg-muted); }
#settings-content .setting-row.focused { background: var(--surface); }
#canvas .settings-layout, .page-cols { gap: 18px; }
#row-info, .side-card { border-radius: 12px; }
.app-frame .actionbar { height: 72px; min-height: 72px; margin: 0 var(--gutter) 14px; padding-inline: 14px; border: 0; border-radius: 14px; background: var(--panel); box-shadow: inset 0 0 0 1px var(--border-strong), 0 10px 30px rgb(0 0 0 / 0.35); }
@media (max-width: 1080px) { .app-frame .looks { grid-template-columns: repeat(3, minmax(0, 1fr)); } }
`)
console.log('layout put in')
