/** Plays the chosen achievement sound in the launcher, as the game would. */
import { settingValue, tx } from './render'
import { icons } from './controls'

let playing: HTMLAudioElement | undefined

export function playAchievementSound(): void {
  const value = settingValue('achievement_sound')
  const volume = settingValue('achievement_volume')
  playing?.pause()
  if (value === 'off') return
  playing = new Audio(`/sounds/achievement-${value === 'default' ? 1 : value}.wav`)
  playing.volume = volume === 'default' ? 0.7 : Math.min(1, (Number.parseInt(volume, 10) || 0) / 100)
  void playing.play().catch(() => undefined)
}

export function renderSoundSample(): string {
  return `<div class="setting-row" data-row-key="achievementSample">
    <div class="setting-info"><div class="setting-label-row"><span class="setting-label">${tx('Hear it')}</span></div></div>
    <div class="setting-control-cell"><button type="button" class="btn sm" data-achievement-sample>${icons.play}<span>${tx('Play the sound')}</span></button></div>
  </div>`
}

export function connectAchievementSound(app: HTMLElement): void {
  app.addEventListener('click', event => {
    if ((event.target as Element).closest('[data-achievement-sample]')) playAchievementSound()
  })
}
