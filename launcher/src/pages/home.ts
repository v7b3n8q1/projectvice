/** The start screen: the name, Play, quick settings and what this player has done so far. */
import { graphicsPresets, matchedPreset, matchesPreset } from '../graphics-presets'
import { getLanguage, t } from '../i18n'
import { activePlayer, playerStats, statsText, updateScene } from '../players'
import { profileLabel } from '../profiles'
import { el, tx } from '../render'
import { drawn } from '../side'
import { state } from '../state'
import { esc } from '../ui'
import type { Page } from '../views'

function renderHome(): string {
  return `<div class="home">
    <h1 class="home-name" dir="ltr">Project<em>Vice</em></h1>
    <div class="home-actions">
      <div id="home-play"></div>
      <button type="button" class="btn home-quick" id="home-quick" popovertarget="quick-menu">${drawn.sliders}<span>${tx('Quick settings')}</span>${drawn.down}</button>
    </div>
    <dl class="home-stats" id="home-stats"></dl>
    <div class="quick-menu" popover id="quick-menu" role="group" aria-label="${tx('Quick settings')}"></div>
  </div>`
}

export function renderHomeStats(): string {
  const stats = statsText(playerStats(activePlayer().id), t, getLanguage())
  const facts: [string, string][] = [['Play time', stats.time], ['Last played', stats.last], ['Average', stats.fps], ['Slowest moments', stats.slow]]
  const { unlocked, total } = stats
  return facts.map(([label, value]) => `<div><dt>${tx(label)}</dt><dd>${esc(value)}</dd></div>`).join('') +
    `<button type="button" class="home-cup" data-tab="Achievements">${drawn.cup}<span><dt>${tx('Achievements')}</dt><dd>${unlocked}${total ? ' / ' + total : ''}${
      total ? `<i class="bar"><s style="width:${Math.round(unlocked * 100 / total)}%"></s></i>` : ''}</dd></span></button>`
}

function renderQuick(): string {
  const presets = graphicsPresets()
  const current = presets.find(matchesPreset)
  const locked = state.hardwarePending || !state.settingsLoaded || state.editingProfile || !!state.graphicsLock?.('preset')
  const matched = !state.hardwarePending && matchesPreset(matchedPreset())
  const names = [...new Set(['Default', state.config.activeProfile, ...Object.keys(state.config.profiles)])]
  return `<h2>${tx('Quality preset')}</h2>
    <div class="quick-looks">${presets.map(item => `<button type="button" data-action="graphics-preset" data-profile="${item.id}"
      aria-pressed="${item === current}"${locked ? ' disabled' : ''}>${tx(item.label)}</button>`).join('')}</div>
    <button type="button" class="btn primary" data-action="match-pc"${locked || matched ? ' disabled' : ''}>${matched ? tx('Settings matched to this PC') : tx('Match my PC')}</button>
    ${names.length > 1 ? `<label><span>${tx('Settings profile')}</span><select class="select-native" data-profile-select aria-label="${tx('Settings profile')}"${state.editingProfile ? ' disabled' : ''}>
      ${names.map(name => `<option value="${esc(name)}"${name === state.config.activeProfile ? ' selected' : ''}>${esc(profileLabel(name))}</option>`).join('')}
    </select></label>` : ''}
    <div class="quick-links">
      ${([['graphics', 'Graphics', drawn.layers], ['display', 'Display', drawn.screen], ['controls', 'Controls', drawn.pad], ['overlay', 'F9 counter', drawn.gauge]] as const)
        .map(([id, label, icon]) => `<button type="button" data-jump-settings="${id}">${icon}<span>${tx(label)}</span></button>`).join('')}
    </div>`
}

const drawnHtml = new WeakMap<HTMLElement, string>()
function put(id: string, html: string): void {
  const host = el(id)
  if (!host || drawnHtml.get(host) === html) return
  drawnHtml.set(host, html)
  host.innerHTML = html
}

export function updateHome(): void {
  updateScene()
  put('home-stats', renderHomeStats())
  put('quick-menu', renderQuick())
  const name = el('chip-profile-name')
  if (name) name.textContent = profileLabel(state.config.activeProfile)
}

/** What sits at the bottom right of the start screen, and the profile at the left. */
export function homeChips(): string {
  return `<button type="button" class="chip home-only" id="chip-profile" popovertarget="quick-menu">${drawn.layers}<bdi id="chip-profile-name"></bdi>${drawn.down}</button>`
}
export function homeLinks(): string {
  return `<button type="button" class="chip home-only" data-action="report-issue">${drawn.flag}<span>${tx('Report issue')}</span></button>
    <button type="button" class="chip home-only" data-jump-settings="launcher" data-focus-path="gameDir">${drawn.folder}<span>${tx('Files')}</span></button>`
}

/** Beside the button that opened it, and never off the window. */
function placeQuick(): void {
  const menu = el('quick-menu')
  const from = el('home-quick')?.getBoundingClientRect()
  if (!menu || !from) return
  const height = menu.offsetHeight
  menu.style.left = Math.max(12, Math.min(from.left, innerWidth - menu.offsetWidth - 12)) + 'px'
  menu.style.top = Math.max(12, Math.min(from.bottom + 8, innerHeight - height - 12)) + 'px'
}

export const homePage: Page = {
  render: renderHome,
  mounted: () => {
    updateHome()
    el('quick-menu')?.addEventListener('toggle', placeQuick)
  },
  update: updateHome,
}
