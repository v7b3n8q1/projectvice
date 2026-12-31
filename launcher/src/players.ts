/** Who plays: the list kept in the config, their pictures, and what they have done. */
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { ACHIEVEMENTS } from './achievement-list'
import { t } from './i18n'
import { contrastInkForHex, resolveEffectiveTokens } from './palette'
import { el, tx } from './render'
import { drawn } from './side'
import { state } from './state'
import type { Player, PlayerRecord, Theme } from './types'
import { esc } from './ui'

export const DEFAULT_PLAYER: Player = {
  id: 'one', name: 'Player', background: 'sunset', overlayColor: '', photo: 0, wallpaper: 0,
  language: 'en', theme: { preset: 'ember', colors: {} }, dataDir: '', profile: '', panel: {},
}

/** Installations from before there were players: everything so far is the first one's. */
export function ensurePlayers(): void {
  state.config.players ??= []
  if (!state.config.players.length) state.config.players = [{ ...structuredClone(DEFAULT_PLAYER) }]
  if (!state.config.players.some(player => player.id === state.config.activePlayer)) {
    state.config.activePlayer = state.config.players[0].id
  }
}

export function activePlayer(): Player {
  return state.config?.players?.find(player => player.id === state.config.activePlayer) ?? DEFAULT_PLAYER
}

export function playerTheme(player: Player): Theme {
  return player.id === state.config.activePlayer ? state.config.theme : player.theme
}

const nothing: PlayerRecord = { stats: { totalSeconds: 0, lastPlayed: 0, lastSeconds: 0, lastFps: 0 }, achievements: [], saves: 0 }

export function playerStats(id: string): PlayerRecord {
  return state.records[id] ?? nothing
}

export async function refreshRecords(): Promise<void> {
  try {
    state.records = await invoke<Record<string, PlayerRecord>>('player_records', { config: state.config })
  } catch {
    // Statistics are never worth an error message.
  }
}

/** Reads what the players have done now, and again as the game adds to it. */
export function watchRecords(changed: () => void): void {
  const read = () => void refreshRecords().then(changed)
  read()
  void listen('player-stats', read)
}

type Translate = typeof t

export function statsText({ stats, achievements }: PlayerRecord, translate: Translate, language: string, now = Date.now()) {
  const hours = stats.totalSeconds / 3600
  const time = !stats.totalSeconds ? '—' : hours < 1 ? translate('{0} min', Math.max(1, Math.round(stats.totalSeconds / 60)))
    : translate('{0} h', hours.toLocaleString(language, { maximumFractionDigits: hours < 100 ? 1 : 0 }))
  const day = (ms: number) => new Date(ms).setHours(0, 0, 0, 0)
  const days = stats.lastPlayed ? Math.round((day(now) - day(stats.lastPlayed * 1000)) / 864e5) : -1
  const last = days < 0 ? '—' : days < 7 ? new Intl.RelativeTimeFormat(language, { numeric: 'auto' }).format(-days, 'day')
    : new Date(stats.lastPlayed * 1000).toLocaleDateString(language, { day: 'numeric', month: 'short', year: 'numeric' })
  return {
    time, last,
    fps: stats.lastFps ? translate('{0} FPS', Math.round(stats.lastFps)) : '—',
    slow: stats.lastSlowFps ? translate('{0} FPS', Math.round(stats.lastSlowFps)) : '—',
    unlocked: achievements.filter(item => item.unlocked).length,
    total: ACHIEVEMENTS.size,
  }
}

// ---- pictures

const pictures = new Map<string, string>()
const loading = new Map<string, Set<() => void>>()
export type PictureKind = 'photo' | 'wallpaper'

/** The address of a saved picture, once it is loaded. Loading it calls `redraw`. */
export function picture(player: Player, kind: PictureKind, redraw: () => void): string {
  if (!player[kind]) return ''
  const key = `${player.id}/${kind}/${player[kind]}`
  const url = pictures.get(key)
  if (url) return url
  const waiting = loading.get(key)
  if (waiting) {
    waiting.add(redraw)
    return ''
  }
  loading.set(key, new Set([redraw]))
  void invoke<ArrayBuffer>('player_picture', { id: player.id, kind }).then(bytes => {
    pictures.set(key, URL.createObjectURL(new Blob([bytes], { type: 'image/jpeg' })))
    for (const draw of loading.get(key) ?? []) draw()
  }).catch(() => undefined)
  return ''
}

/** Crop to the shape the launcher shows and keep it small. The chosen file itself stays where it is. */
export async function savePicture(player: Player, kind: PictureKind, file: Blob): Promise<void> {
  const image = await createImageBitmap(file).catch(() => { throw t('Choose a picture file.') })
  const [width, height] = kind === 'photo' ? [256, 256] : [1920, 1200]
  const canvas = document.createElement('canvas')
  const scale = Math.max(width / image.width, height / image.height)
  const shrink = Math.min(1, scale) / scale
  canvas.width = Math.round(width * shrink)
  canvas.height = Math.round(height * shrink)
  const [w, h] = [image.width * scale * shrink, image.height * scale * shrink]
  canvas.getContext('2d')!.drawImage(image, (canvas.width - w) / 2, (canvas.height - h) / 2, w, h)
  image.close()
  const blob = await new Promise<Blob | null>(resolve => canvas.toBlob(resolve, 'image/jpeg', 0.88))
  if (!blob) throw t('Choose a picture file.')
  await invoke<void>('save_player_picture', { id: player.id, kind, data: [...new Uint8Array(await blob.arrayBuffer())] })
  player[kind]++
}

export async function removePicture(player: Player, kind: PictureKind): Promise<void> {
  await invoke<void>('save_player_picture', { id: player.id, kind, data: [] })
  player[kind] = 0
}

/** The player's own picture, or the first letter of the name on their color. */
export function avatar(player: Player, redraw: () => void = updatePlayerChip): string {
  const url = picture(player, 'photo', redraw)
  const { accent } = resolveEffectiveTokens(playerTheme(player))
  return url ? `<span class="avatar"><img src="${esc(url)}" alt=""></span>`
    : `<span class="avatar" style="--c:${accent};color:${contrastInkForHex(accent)}">${esc([...player.name.trim()][0]?.toLocaleUpperCase() ?? '?')}</span>`
}

const chipInner = () => `${avatar(activePlayer())}<bdi>${esc(activePlayer().name)}</bdi>${drawn.down}`

export function playerChip(): string {
  return `<button type="button" class="player-chip" id="player-chip" data-tab="Players" title="${tx('Players')}">${chipInner()}</button>`
}

export function updatePlayerChip(): void {
  const chip = el('player-chip')
  if (chip) chip.innerHTML = chipInner()
}

/** The start screen's background: the sunset, the player's own picture, or plain. */
export function updateScene(): void {
  const scene = el('scene')
  const photo = el('scene-photo')
  if (!scene || !photo) return
  const player = activePlayer()
  const url = player.background === 'photo' ? picture(player, 'wallpaper', updateScene) : ''
  scene.dataset.background = player.background
  photo.style.backgroundImage = url ? `url("${url}")` : ''
}
