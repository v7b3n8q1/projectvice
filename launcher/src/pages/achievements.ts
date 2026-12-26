/** What this player has unlocked. The game reports numbers; the list stays on this PC. */
import { ACHIEVEMENTS } from '../achievement-list'
import { getLanguage, t } from '../i18n'
import { activePlayer, avatar, playerStats, refreshRecords, statsText } from '../players'
import { el, tx } from '../render'
import { drawn } from '../side'
import { state } from '../state'
import type { Achievement } from '../types'
import { esc } from '../ui'
import type { Page } from '../views'

const day = (seconds: number) => new Date(seconds * 1000).toLocaleDateString(getLanguage(), { day: 'numeric', month: 'long', year: 'numeric' })

function row(item: Achievement): string {
  const done = !!item.unlocked
  const info = ACHIEVEMENTS.get(item.id)
  const secret = !done && info?.hidden
  const name = secret ? t('Hidden achievement') : info?.name ?? t('Achievement #{0}', item.id)
  const about = secret ? t('Keep playing to discover it.') : info ? getLanguage() === 'pl' ? info.pl : info.about : ''
  return `<li class="achievement${done ? ' on' : ''}"><span>${done ? drawn.cup : drawn.lock}</span><div><strong${secret ? '' : ' dir="ltr"'}>${esc(name)}</strong>
    ${about ? `<small>${esc(about)}</small>` : ''}
    ${done ? `<small class="when">${tx('Unlocked {0}', day(item.unlocked))}</small>` : item.progress ? `<div class="so-far"><i class="bar"><s style="width:${Math.min(100, item.progress)}%"></s></i>${item.progress}%</div>` : ''}</div>
    ${info?.score ? `<b>${info.score} G</b>` : ''}</li>`
}

/** Every achievement of the game: first the unlocked ones, then what is under way, then the rest in the game's order. */
export function allAchievements(reported: readonly Achievement[]): Achievement[] {
  const known = new Map(reported.map(item => [item.id, item]))
  const rest = [...ACHIEVEMENTS.keys()].filter(id => !known.has(id)).map(id => ({ id, unlocked: 0, progress: 0 }))
  return [...reported, ...rest].sort((a, b) => b.unlocked - a.unlocked || b.progress - a.progress || Number(a.id) - Number(b.id))
}

export function renderList(): string {
  const record = playerStats(activePlayer().id)
  const { unlocked, total } = statsText(record, t, getLanguage())
  const score = record.achievements.reduce((sum, item) => sum + (item.unlocked ? ACHIEVEMENTS.get(item.id)?.score ?? 0 : 0), 0)
  return `<header>${avatar(activePlayer(), draw)}<div><h1>${tx('Achievements')}</h1><p><bdi>${esc(activePlayer().name)}</bdi> · ${tx('kept on this PC')}</p></div>
      <button type="button" class="chip" data-jump-settings="overlay">${drawn.gauge}<span>${tx('Sound')}</span></button>
      <div class="achievement-sum" dir="ltr"><b>${unlocked}</b> / ${total} · ${score} G<i class="bar"><s style="width:${Math.round(unlocked * 100 / total)}%"></s></i></div></header>
    <ul class="achievements">${allAchievements(record.achievements).map(row).join('')}</ul>`
}

function draw(): void {
  const host = el('achievement-page')
  if (host && state.tab === 'Achievements') host.innerHTML = renderList()
}

export const achievementsPage: Page = {
  render: () => `<div class="achievement-page" id="achievement-page">${renderList()}</div>`,
  mounted: () => { void refreshRecords().then(draw) },
}
