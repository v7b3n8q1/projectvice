/** The list of settings and pages at the side of Settings, Players, Saves and System. */
import { icons, settingsTabs } from './controls'
import { tx } from './render'
import { state } from './state'
import type { SettingsTab, Tab } from './types'
import { esc } from './ui'

const line = (path: string) => `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${path}"/></svg>`

export const drawn = {
  layers: line('M12 3l9 5l-9 5l-9-5zM3 12.5l9 5l9-5'),
  screen: line('M3 5h18v11H3zM9 20h6M12 16v4'),
  pad: line('M7 8h10a4 4 0 0 1 4 4.5c-.3 3-1.5 5-3 5s-2-2.5-3.5-2.5h-5C8 15 7.5 17.5 6 17.5s-2.700-2-3-5A4 4 0 0 1 7 8M8 10.5v3M6.5 12h3'),
  gauge: line('M4 17a8 8 0 1 1 16 0M12 16l4-5'),
  play: line('M8 5v14l11-7z'),
  cog: line('M12 8.5a3.5 3.5 0 1 0 0 7a3.5 3.5 0 0 0 0-7M12 3v2.5M12 18.5V21M3 12h2.5M18.5 12H21M5.600 5.600l1.800 1.800M16.600 16.600l1.800 1.800M18.400 5.600l-1.800 1.800M7.400 16.600l-1.800 1.800'),
  user: line('M12 12a4 4 0 1 0 0-8a4 4 0 0 0 0 8M4.5 20c.8-3.800 3.700-5.5 7.5-5.5s6.700 1.700 7.5 5.5'),
  sliders: line('M4 7h9M17 7h3M4 17h3M11 17h9M15 4.800v4.400M9 14.800v4.400'),
  folder: line('M3 19V5.5h6.5l2 2.5H21v11z'),
  pc: line('M4 5h16v10H4zM2 19h20'),
  cup: line('M8 4h8v6a4 4 0 0 1-8 0zM8 6H4.5c0 3 1.5 5 3.800 5M16 6h3.5c0 3-1.5 5-3.800 5M12 14v4M8.5 20h7'),
  lock: line('M6 11h12v9H6zM8.5 11V8a3.5 3.5 0 0 1 7 0v3'),
  flag: line('M5 21V4h13l-2.5 4L18 12H5'),
  down: line('M7 10l5 5l5-5'),
  plus: line('M12 5v14M5 12h14'),
  save: line('M5 4h11l3 3v13H5zM8 4v5h7V4M8 20v-6h8v6'),
}

const settingIcons: Partial<Record<SettingsTab, string>> = {
  graphics: drawn.layers, display: drawn.screen, controls: drawn.pad, overlay: drawn.gauge,
  game: drawn.play, advanced: drawn.cog, launcher: drawn.sliders,
}
const pageIcons: [Tab, string][] = [['Players', drawn.user], ['Saves', drawn.save], ['System', drawn.pc]]

/** Pages that show the list. Settings draws its own copy, with the search box working in place. */
export const sidePages: Tab[] = ['Players', 'Saves', 'System', 'Logs']

export function sideMenu(): string {
  const page = state.tab === 'Logs' ? 'System' : state.tab
  const setting = ({ id, label }: { id: SettingsTab; label: string }) => `<button type="button" role="tab" class="tab" id="category-${id}"
    aria-controls="settings-content" aria-selected="false" data-settings-tab="${id}">${settingIcons[id] ?? ''}<span>${tx(label)}</span></button>`
  return `<div class="search-wrap">
      <span class="search-icon">${icons.search}</span>
      <input type="text" class="input" id="setting-search" value="${esc(state.search)}"
        placeholder="${tx('Find a setting')}" autocomplete="off" spellcheck="false"
        aria-label="${tx('Search settings')}" aria-keyshortcuts="/ Control+k Control+f">
      <button type="button" class="search-clear" id="search-clear" data-action="clear-search" aria-label="${tx('Clear search')}"${state.search ? '' : ' hidden'}>${icons.close}</button>
    </div>
    <div class="tab-track" role="tablist" aria-orientation="vertical" aria-label="${tx('Settings categories')}">
      <span class="ul"></span>
      <small role="presentation">${tx('Game')}</small>
      ${settingsTabs.filter(tab => tab.id !== 'launcher').map(setting).join('')}
      <small role="presentation">ProjectVice</small>
      ${settingsTabs.filter(tab => tab.id === 'launcher').map(setting).join('')}
      ${pageIcons.map(([id, icon]) => `<button type="button" role="tab" class="tab" id="side-${id}" aria-controls="pane"
        aria-selected="${id === page}" data-tab="${id}">${icon}<span>${tx(id)}</span></button>`).join('')}
    </div>`
}
