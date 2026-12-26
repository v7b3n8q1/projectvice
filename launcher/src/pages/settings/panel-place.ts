import { t } from '../../i18n'
import { tx } from '../../render'
import { saveTitleSetting } from '../../persistence'
import { el, settingValue } from '../../render'
import { state } from '../../state'
import { views } from '../../views'

// The preview of the F9 overlay on a small screen: dragged, or moved with the arrow keys, to where it should stand.
// Sizes and places follow crates/larp-gpu/src/overlay/fit.rs (`corner`) and the layouts of crates/larp-overlay.

type Look = 'new' | 'classic'
/** Each picture's size in the overlay's own units: larp-overlay's `f9-*` previews. */
const sizes: Record<Look, { short: [number, number]; full: [number, number] }> = {
  new: { short: [290, 120], full: [316, 550] },
  classic: { short: [540, 52], full: [330, 622] },
}
const corners: Record<string, [number, number]> = {
  default: [0, 0], 'top-left': [0, 0], 'top-right': [100, 0], 'bottom-left': [0, 100], 'bottom-right': [100, 100],
}
/** Closer than this to an edge, in percent of the free room, it stands at the edge. */
const SNAP = 4
let full = false

const look = (): Look => settingValue('panel_style') === 'classic' ? 'classic' : 'new'
const percent = (key: string, fallback: number) => {
  const value = Number.parseInt(settingValue(key), 10)
  return Number.isFinite(value) ? value : fallback
}

export function panelPlace(): [number, number] {
  const saved = settingValue('panel_position')
  return corners[saved] ?? [percent('panel_x', 0), percent('panel_y', 0)]
}

/** What to save for a place: one of the corners, or Custom with its two shares. */
export function placeSettings([x, y]: [number, number]): Record<string, string> {
  const snap = (v: number) => v <= SNAP ? 0 : v >= 100 - SNAP ? 100 : Math.round(v)
  const at: [number, number] = [snap(x), snap(y)]
  const corner = Object.keys(corners).find(key => corners[key][0] === at[0] && corners[key][1] === at[1])
  return corner ? { panel_position: corner } : { panel_position: 'custom', panel_x: `${at[0]}%`, panel_y: `${at[1]}%` }
}

/** The overlay's box on a screen of `width` by `height` pixels, and the free room it moves in. */
export function panelBox(width: number, height: number, [w, h]: [number, number], size: number) {
  const unit = height / 720
  const inset = Math.round(11 * unit)
  const scale = Math.min(Math.max(0.64 * unit * size / 100, 11 / 13.5 * Math.min(size, 100) / 100),
    (width - 2 * inset) / w, (height - 2 * inset) / h)
  return { inset, width: w * scale, height: h * scale, freeX: width - 2 * inset - w * scale, freeY: height - 2 * inset - h * scale }
}

export function renderPanelPlace(): string {
  const button = (on: boolean, label: string) => `<button type="button" data-panel-full="${on ? 1 : ''}" aria-pressed="${full === on}">${tx(label)}</button>`
  return `<div class="panel-place" id="panel-place">
      <div class="pp-screen" id="pp-screen">
        <span class="pp-ground" aria-hidden="true"></span>
        <button type="button" class="pp-box" id="pp-box" aria-label="${tx('F9 overlay. Drag it, or move it with the arrow keys.')}"><img alt="" draggable="false"></button>
      </div>
      <div class="pp-foot"><p>${tx('Drag the overlay to where you want it. Near a corner it snaps to it.')}</p>
        <div class="pp-size" role="group" aria-label="${tx('Overlay shown in the preview')}">${button(false, 'Short')}${button(true, 'Debug')}</div></div>
    </div>`
}

function shape(): [number, number] {
  const { width, height } = window.screen
  return width > 0 && height > 0 ? [width * window.devicePixelRatio, height * window.devicePixelRatio] : [1920, 1080]
}

export function syncPanelPlace(at = panelPlace()): void {
  const screen = el('pp-screen'), box = el('pp-box')
  if (!screen || !box) return
  const [width, height] = shape()
  screen.style.aspectRatio = `${width} / ${height}`
  const kind = full ? 'full' : 'short'
  const fit = panelBox(width, height, sizes[look()][kind], percent('panel_scale', 100))
  box.style.left = `${(fit.inset + fit.freeX * at[0] / 100) / width * 100}%`
  box.style.top = `${(fit.inset + fit.freeY * at[1] / 100) / height * 100}%`
  box.style.width = `${fit.width / width * 100}%`
  box.style.height = `${fit.height / height * 100}%`
  const picture = box.querySelector('img')!
  const source = `/f9/${look()}-${kind}.png`
  if (picture.getAttribute('src') !== source) picture.src = source
  for (const item of document.querySelectorAll<HTMLElement>('[data-panel-full]')) {
    item.setAttribute('aria-pressed', String(full === !!item.dataset.panelFull))
  }
}

function save(at: [number, number]): void {
  const next = placeSettings(at)
  for (const [key, value] of Object.entries(next)) if (settingValue(key) !== value) saveTitleSetting(key, value, t('Performance overlay position'))
  views.refreshSettingsViewPreservingFocus()
  syncPanelPlace()
}

const clamp = (v: number) => Math.min(100, Math.max(0, v))

export function connectPanelPlace(app: HTMLElement): void {
  // Each redraw of the page makes a new screen.
  new MutationObserver(() => {
    const screen = el('pp-screen')
    if (screen && !screen.style.aspectRatio) syncPanelPlace()
  }).observe(app, { childList: true, subtree: true })
  app.addEventListener('pointerdown', event => {
    const box = (event.target as Element).closest<HTMLElement>('#pp-box')
    const screen = el('pp-screen')
    if (!box || !screen || event.button !== 0 || state.editingProfile || state.updateInstalling) return
    event.preventDefault()
    box.focus({ preventScroll: true })
    const [width, height] = shape()
    const fit = panelBox(width, height, sizes[look()][full ? 'full' : 'short'], percent('panel_scale', 100))
    const area = screen.getBoundingClientRect(), start = panelPlace()
    let at = start
    const move = (e: PointerEvent) => {
      const along = (from: number, pixels: number, free: number) => free > 0 ? clamp(from + pixels / free * 100) : from
      at = [along(start[0], (e.clientX - event.clientX) * width / area.width, fit.freeX),
        along(start[1], (e.clientY - event.clientY) * height / area.height, fit.freeY)]
      syncPanelPlace(at)
    }
    const end = (e: Event) => {
      box.removeEventListener('pointermove', move)
      box.removeEventListener('pointerup', end)
      box.removeEventListener('pointercancel', end)
      box.classList.remove('is-dragged')
      if (e.type === 'pointerup' && (at[0] !== start[0] || at[1] !== start[1])) save(at)
      else syncPanelPlace()
    }
    box.setPointerCapture(event.pointerId)
    box.classList.add('is-dragged')
    box.addEventListener('pointermove', move)
    box.addEventListener('pointerup', end)
    box.addEventListener('pointercancel', end)
  })
  // Before the page's own arrow keys, which step from row to row.
  app.addEventListener('keydown', event => {
    const step = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[event.key]
    if (!step || !(event.target as Element).closest('#pp-box')) return
    event.preventDefault()
    event.stopPropagation()
    const far = SNAP + 1, [x, y] = panelPlace()
    // One press leaves an edge, or reaches it.
    save([clamp(x + step[0] * far), clamp(y + step[1] * far)])
    el('pp-box')?.focus({ preventScroll: true })
  }, true)
  app.addEventListener('click', event => {
    const button = (event.target as Element).closest<HTMLElement>('[data-panel-full]')
    if (!button) return
    full = !!button.dataset.panelFull
    syncPanelPlace()
  })
  app.addEventListener('input', event => {
    if ((event.target as HTMLElement).dataset.slider === 'panel_scale') requestAnimationFrame(() => syncPanelPlace())
  })
}
