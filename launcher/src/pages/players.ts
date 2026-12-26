/** "Who is playing?": the players, and how the launcher and the counter look for the active one. */
import { invoke } from '@tauri-apps/api/core'
import { confirmAction } from '../confirm'
import { setNotice } from '../feedback'
import { flushPendingWrites } from '../flush'
import { getLanguage, LAUNCHER_LANGUAGES, t } from '../i18n'
import { applyThemeToDocument, isValidHex, LAUNCHER_COLORS, resolveEffectiveTokens, themeFromColor } from '../palette'
import { saveConfig, saveTitleSetting } from '../persistence'
import {
  activePlayer, avatar, DEFAULT_PLAYER, picture, type PictureKind, playerStats, refreshRecords, removePicture, savePicture,
  statsText, updatePlayerChip, updateScene,
} from '../players'
import { profileEditBlocked } from '../profiles'
import { el, settingValue, tx } from '../render'
import { sunset } from '../scene'
import { drawn } from '../side'
import { state } from '../state'
import type { Config, Player, PlayerBackground, Values } from '../types'
import { esc } from '../ui'
import { type Page, views } from '../views'
import { icons } from '../controls'

const COUNTER_COLORS = ['#e42539', '#ff7a2f', '#e8488f', '#8f5bff', '#3f8cff', '#5ee08a', '#f6f4f4']
const MAX_PLAYERS = 12

function card(player: Player): string {
  const active = player.id === state.config.activePlayer
  const record = playerStats(player.id)
  const { time, last, unlocked } = statsText(record, t, getLanguage())
  const line = record.stats.totalSeconds ? `${time} · ${last}` : t('new game')
  return `<div class="player-card${active ? ' on' : ''}">
    <button type="button" class="player-pick" data-player="${player.id}" aria-pressed="${active}"${active || profileEditBlocked() ? ' disabled' : ''}>
      ${avatar(player, redraw)}<strong><bdi>${esc(player.name)}</bdi></strong>
      <span>${esc(line)}</span><small>${tx('Achievements: {0} · Saves: {1}', unlocked, record.saves)}</small>
    </button>
    ${active ? `<span class="player-now">${tx('Chosen')}</span>` : `<button type="button" class="player-remove" data-player-remove="${player.id}" title="${tx('Remove player')}" aria-label="${tx('Remove player')} ${esc(player.name)}">${icons.trash}</button>`}
  </div>`
}

function swatches(group: string, colors: readonly string[], current: string, label: string): string {
  const own = !colors.includes(current) && isValidHex(current)
  return `<div class="swatches" role="group" aria-label="${esc(label)}">${colors.map(color => `<button type="button" style="--c:${color}" data-${group}="${color}" aria-pressed="${color === current}" aria-label="${color}"></button>`).join('')}
    <label class="own${own ? ' on' : ''}" style="--c:${own ? current : 'transparent'}" title="${tx('Own color')}">${own ? '' : drawn.plus}<input type="color" data-own="${group}" value="${isValidHex(current) ? current : colors[0]}" aria-label="${tx('Own color')}"></label></div>`
}

function counterPreview(color: string): string {
  const line = 'M0 34L34 32L68 35L90 20L112 32L140 34L166 36L190 6L214 33L240 36L262 34L280 18L300 34'
  return `<div class="counter-look" style="--c:${color}" aria-hidden="true"><div><b>57</b><i class="main">FPS</i></div><div><b>29</b><i>${tx('real')}</i></div><div><b>34</b><i>ms</i></div>
    <svg viewBox="0 0 300 42" preserveAspectRatio="none"><path class="fill" d="${line}V42H0Z"/><path d="${line}"/></svg></div>`
}

function renderEdit(): string {
  const player = activePlayer()
  const accent = resolveEffectiveTokens(state.config.theme).accent
  const counter = player.overlayColor || accent
  const wallpaper = picture(player, 'wallpaper', redraw)
  const backgrounds: [PlayerBackground, string, string][] = [
    ['sunset', 'Sunset', sunset('mini')],
    ['photo', 'Own picture', wallpaper ? `<img src="${esc(wallpaper)}" alt="">` : drawn.plus],
    ['plain', 'Plain', ''],
  ]
  const opacity = settingValue('overlay_opacity')
  const style = settingValue('panel_style')
  return `<div class="edit-column"><section class="edit-card player-about">
      <h3>${tx('Picture, name and language')}</h3>
      <div class="player-line">
        <label class="photo-pick" title="${tx('Choose a picture')}">${avatar(player, redraw)}<input type="file" accept="image/*" data-picture="photo" aria-label="${tx('Choose a picture')}"></label>
        <div>
          <div class="player-fields">
            <input class="input" id="player-name" maxlength="15" autocomplete="off" spellcheck="false" dir="auto" value="${esc(player.name)}" aria-label="${tx('Name in the game')}">
            <div class="select-wrap"><select class="select-native" id="player-language" data-launcher-language="1" aria-label="${tx('Launcher Language')}">
              ${LAUNCHER_LANGUAGES.map(([code, label]) => `<option value="${code}"${state.config.language === code ? ' selected' : ''}>${esc(code === 'auto' ? t(label) : label)}</option>`).join('')}
            </select><span class="select-chevron" aria-hidden="true">${icons.chevron}</span></div>
          </div>
          <div class="player-fields">
            <label class="btn sm">${drawn.plus}<span>${tx('Choose a picture')}</span><input type="file" accept="image/*" data-picture="photo"></label>
            ${player.photo ? `<button type="button" class="btn sm ghost" data-picture-remove="photo">${tx('Remove')}</button>` : `<small>${tx('The game shows this name too.')}</small>`}
          </div>
        </div>
      </div>
    </section>
    <section class="edit-card"><h3>${tx('Start screen')}</h3>
      <div class="backgrounds" role="group" aria-label="${tx('Start screen')}">${backgrounds.map(([id, label, html]) => id === 'photo' && !player.wallpaper
        ? `<label class="background"><span>${html}</span>${tx(label)}<input type="file" accept="image/*" data-picture="wallpaper"></label>`
        : `<button type="button" class="background" data-background="${id}" aria-pressed="${player.background === id}"><span>${html}</span>${tx(label)}</button>`).join('')}</div>
      ${player.wallpaper ? `<div class="player-fields"><label class="btn sm">${drawn.plus}<span>${tx('Another picture')}</span><input type="file" accept="image/*" data-picture="wallpaper"></label>
        <button type="button" class="btn sm ghost" data-picture-remove="wallpaper">${tx('Remove')}</button></div>` : ''}
    </section>
    </div><div class="edit-column">
    <section class="edit-card"><h3>${tx('Launcher color')}</h3>${swatches('launcher-color', LAUNCHER_COLORS, accent, t('Launcher color'))}</section>
    <section class="edit-card counter-card">
      <div class="counter-head"><h3>${tx('F9 counter')}</h3>
        <label class="same">${tx('Same as the launcher')}<span class="switch"><input type="checkbox" role="switch" id="counter-same"${player.overlayColor ? '' : ' checked'}><span class="switch-track" aria-hidden="true"></span></span></label></div>
      <div class="counter-body"><div>
        ${swatches('counter-color', COUNTER_COLORS, counter, t('F9 counter'))}
        <div class="player-fields">
          <label><small>${tx('Style')}</small><div class="select-wrap"><select class="select-native" id="counter-style">
            <option value="default">${tx('New')}</option><option value="classic"${style === 'classic' ? ' selected' : ''}>${tx('Classic')}</option></select><span class="select-chevron" aria-hidden="true">${icons.chevron}</span></div></label>
          <label><small>${tx('Overlay opacity')}</small><div class="select-wrap"><select class="select-native" id="counter-opacity">
            ${['default', ...(state.definitions.get('overlay_opacity')?.choices ?? [])].map(value => `<option value="${esc(value)}"${opacity === value ? ' selected' : ''}>${value === 'default' ? tx('Default') : esc(value)}</option>`).join('')}
          </select><span class="select-chevron" aria-hidden="true">${icons.chevron}</span></div></label>
        </div>
        <button type="button" class="link-btn" data-jump-settings="overlay">${tx('Size and place')}</button>
      </div>${counterPreview(counter)}</div>
    </section></div>
    <div class="player-foot"><small>${tx('Changes save by themselves. The counter changes the next time you play.')}</small>
      <button type="button" class="btn" data-player-reset>${tx('Restore the default look')}</button></div>`
}

function render(): string {
  const { players } = state.config
  return `<div class="players">
    <header><h1>${tx('Who is playing?')}</h1><p>${tx('Each player has a name, saves, play time, achievements and look of their own.')}</p></header>
    <div class="player-cards" id="player-cards">${players.map(card).join('')}
      ${players.length < MAX_PLAYERS ? `<button type="button" class="player-card add" data-player-add${profileEditBlocked() ? ' disabled' : ''}>${drawn.plus}<strong>${tx('New player')}</strong><span>${tx('Starts from the beginning')}</span></button>` : ''}</div>
    <div class="player-edit" id="player-edit">${renderEdit()}</div>
  </div>`
}

function redraw(): void {
  updatePlayerChip()
  updateScene()
  if (state.tab === 'Players') views.renderPane()
}

let connected = false
/** Another page can finish what depends on the shell: its language, paths and settings. */
export type AfterSwitch = () => Promise<void>

export function connectPlayers(app: HTMLElement, after: AfterSwitch): void {
  if (connected) return
  connected = true
  const save = () => void saveConfig().catch(() => undefined)
  const guard = (work: Promise<unknown>) => void work.catch(error => setNotice(error, true))

  async function change(id: string, add?: Player): Promise<void> {
    if (profileEditBlocked() || state.process?.active || state.starting) {
      setNotice(t('Close the game before changing the player.'), true)
      return
    }
    state.editingProfile = true
    views.updateChrome()
    try {
      await flushPendingWrites()
      if (state.saveError) throw t('Save failed')
      const config = structuredClone(state.config)
      if (add) config.players.push(add)
      const [next, values] = await invoke<[Config, Values]>('switch_player', { config, id })
      state.config = next
      state.values = values
      state.settingsLoaded = true
      applyThemeToDocument(next.theme)
      await refreshRecords()
      await after()
    } finally {
      state.editingProfile = false
      redraw()
      views.updateChrome()
    }
  }

  app.addEventListener('click', event => {
    const button = (event.target as Element).closest<HTMLElement>('button')
    if (!button || !button.closest('.players')) return
    const { dataset } = button
    const player = activePlayer()
    if (dataset.player) guard(change(dataset.player))
    else if (dataset.playerAdd !== undefined) {
      const names = new Set(state.config.players.map(item => item.name))
      let index = state.config.players.length + 1
      while (names.has(t('Player {0}', index))) index++
      const id = Array.from(crypto.getRandomValues(new Uint8Array(6)), byte => byte.toString(16).padStart(2, '0')).join('')
      guard(change(id, { ...structuredClone(DEFAULT_PLAYER), id, name: t('Player {0}', index).slice(0, 15), language: state.config.language })
        .then(() => { el<HTMLInputElement>('player-name')?.focus(); el<HTMLInputElement>('player-name')?.select() }))
    } else if (dataset.playerRemove) guard(remove(dataset.playerRemove))
    else if (dataset.launcherColor) setLauncher(dataset.launcherColor)
    else if (dataset.counterColor) { player.overlayColor = dataset.counterColor; save(); redraw() }
    else if (dataset.background) { player.background = dataset.background as PlayerBackground; save(); redraw() }
    else if (dataset.pictureRemove) {
      const kind = dataset.pictureRemove as PictureKind
      guard(removePicture(player, kind).then(() => {
        if (kind === 'wallpaper' && player.background === 'photo') player.background = 'sunset'
        save(); redraw()
      }))
    } else if (dataset.playerReset !== undefined) {
      player.background = 'sunset'
      player.overlayColor = ''
      for (const key of ['panel_style', 'overlay_opacity']) saveTitleSetting(key, 'default')
      setLauncher(LAUNCHER_COLORS[0])
    }
  })

  async function remove(id: string): Promise<void> {
    const player = state.config.players.find(item => item.id === id)
    if (!player || id === state.config.activePlayer) return
    const folder = player.dataDir ? `<p>${tx('The saves stay on the disk, in {0}.', player.dataDir)}</p>` : ''
    if (!await confirmAction(t('Remove {0}?', player.name), `<p>${tx('The player leaves the list, with the picture and the look.')}</p>${folder}`, t('Remove player'))) return
    state.config.players = state.config.players.filter(item => item.id !== id)
    save()
    redraw()
  }

  function setLauncher(color: string): void {
    state.config.theme = themeFromColor(color)
    applyThemeToDocument(state.config.theme)
    save()
    redraw()
    views.updateChrome()
  }

  app.addEventListener('input', event => {
    const input = event.target as HTMLInputElement
    if (input.id === 'player-name') {
      const name = input.value.trim()
      if (!name) return
      activePlayer().name = name
      updatePlayerChip()
      const shown = document.querySelector('.player-card.on strong bdi')
      if (shown) shown.textContent = name
    } else if (input.dataset.own === 'launcher-color') {
      state.config.theme = themeFromColor(input.value)
      applyThemeToDocument(state.config.theme)
    }
  })

  app.addEventListener('change', event => {
    const input = event.target as HTMLInputElement
    const player = activePlayer()
    if (input.id === 'player-name') {
      if (!input.value.trim()) input.value = player.name
      save(); redraw()
    } else if (input.dataset.own === 'launcher-color') setLauncher(input.value)
    else if (input.dataset.own === 'counter-color') { player.overlayColor = input.value; save(); redraw() }
    else if (input.id === 'counter-same') {
      player.overlayColor = input.checked ? '' : resolveEffectiveTokens(state.config.theme).accent
      save(); redraw()
    } else if (input.id === 'counter-style') saveTitleSetting('panel_style', input.value)
    else if (input.id === 'counter-opacity') saveTitleSetting('overlay_opacity', input.value)
    else if (input.dataset.picture && input.files?.[0]) {
      const kind = input.dataset.picture as PictureKind
      guard(savePicture(player, kind, input.files[0]).then(() => {
        if (kind === 'wallpaper') player.background = 'photo'
        save(); redraw()
      }))
    }
  })
}

export const playersPage: Page = { render, restoreFocus: true, mounted: () => { void refreshRecords().then(drawCards) } }

function drawCards(): void {
  const host = el('player-cards')
  if (!host) return
  for (const player of state.config.players) {
    const button = host.querySelector(`[data-player="${player.id}"]`)?.closest('.player-card')
    if (button) button.outerHTML = card(player)
  }
}
