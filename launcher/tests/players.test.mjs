import assert from 'node:assert/strict'
import test from 'node:test'
import { readFileSync } from 'node:fs'
import { registerHooks } from 'node:module'
registerHooks({
  resolve(specifier, context, next) {
    return next(specifier.startsWith('.') && !/\.[jt]s$/.test(specifier) ? specifier + '.ts' : specifier, context)
  },
})
const { setLanguage, t } = await import('../src/i18n.ts')
const { isValidHex, LAUNCHER_COLORS, resolveEffectiveTokens, themeFromColor, THEME_TOKENS } = await import('../src/palette.ts')
const { activePlayer, ensurePlayers, playerTheme, statsText } = await import('../src/players.ts')
const { state } = await import('../src/state.ts')
const { ACHIEVEMENTS } = await import('../src/achievement-list.ts')
const { allAchievements, renderList } = await import('../src/pages/achievements.ts')

const luminance = hex => [1, 3, 5].map(i => Number.parseInt(hex.slice(i, i + 2), 16) / 255)
  .map(c => c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4).reduce((sum, c, i) => sum + c * [0.2126, 0.7152, 0.0722][i], 0)
const contrast = (a, b) => (Math.max(luminance(a), luminance(b)) + 0.05) / (Math.min(luminance(a), luminance(b)) + 0.05)

test('one color makes a whole readable theme, and the first one is the default look', () => {
  assert.deepEqual(themeFromColor(LAUNCHER_COLORS[0].toUpperCase()), { preset: 'ember', colors: {} })
  for (const color of [...LAUNCHER_COLORS, '#000000', '#ffffff', '#00ff00', '#ffff00']) {
    const theme = themeFromColor(color)
    const tokens = resolveEffectiveTokens(theme)
    for (const { key } of THEME_TOKENS) assert.ok(isValidHex(tokens[key]), color + ' ' + key)
    assert.equal(tokens.accent, color)
    for (const surface of ['bg', 'bg-elevated', 'surface']) {
      assert.ok(contrast(tokens.fg, tokens[surface]) >= 7, color + ' text on ' + surface)
      assert.ok(contrast(tokens['fg-muted'], tokens[surface]) >= 4.5, color + ' muted text on ' + surface)
    }
  }
})

test('an installation from before there were players keeps everything for the first one', () => {
  state.config = { theme: { preset: 'vice', colors: {} } }
  ensurePlayers()
  assert.equal(state.config.players.length, 1)
  assert.equal(activePlayer().id, state.config.activePlayer)
  assert.equal(activePlayer().dataDir, '')
  assert.equal(playerTheme(activePlayer()), state.config.theme)
  const first = state.config.players[0]
  state.config.players.push({ ...first, id: 'two' })
  state.config.activePlayer = 'gone'
  ensurePlayers()
  assert.equal(state.config.activePlayer, first.id)
  assert.equal(state.config.players.length, 2)
})

test('play time, the last day and the average read naturally in every size', async () => {
  globalThis.document ??= { documentElement: {} }
  await setLanguage('en', null)
  const now = new Date(2026, 11, 26, 0, 30).getTime()
  const at = (totalSeconds, lastPlayed, lastFps = 0, lastSlowFps = undefined) => statsText({ achievements: [{ id: '1', unlocked: 5, progress: 100 }, { id: '2', unlocked: 0, progress: 3 }], saves: 0,
    stats: { totalSeconds, lastPlayed: lastPlayed / 1000, lastSeconds: 0, lastFps, lastSlowFps } }, t, 'en', now)
  assert.deepEqual(at(0, 0), { time: '—', last: '—', fps: '—', slow: '—', unlocked: 1, total: 55 })
  assert.equal(at(20, now).time, '1 min')
  assert.equal(at(51120, now, 29.3).time, '14.2 h')
  assert.equal(at(51120, now, 29.3).fps, '29 FPS')
  // Statistics kept before 0.3.1 have no slowest moments.
  assert.equal(at(51120, now, 29.3).slow, '—')
  assert.equal(at(51120, now, 29.3, 22.4).slow, '22 FPS')
  assert.equal(at(400 * 3600 + 900, now).time, '400 h')
  assert.equal(at(60, now).last, 'today')
  // Forty minutes ago, but before midnight.
  assert.equal(at(60, now - 40 * 60000).last, 'yesterday')
  assert.equal(at(60, now - 40 * 864e5).last, 'Nov 16, 2026')
})

test('the list has every achievement, keeps the hidden ones secret and matches the game side', async () => {
  assert.equal(ACHIEVEMENTS.size, 55)
  assert.equal([...ACHIEVEMENTS.values()].reduce((sum, item) => sum + item.score, 0), 1000)
  assert.equal([...ACHIEVEMENTS.values()].filter(item => item.hidden).length, 28)
  const native = readFileSync(new URL('../../crates/larp-hle/src/achievements/names.rs', import.meta.url), 'utf8')
  assert.deepEqual([...native.matchAll(/^    \((".*"), (\d+)\),$/gm)].map(m => [JSON.parse(m[1]), Number(m[2])]), [...ACHIEVEMENTS.values()].map(item => [item.name, item.score]))
  const all = allAchievements([{ id: '34', unlocked: 0, progress: 78 }, { id: '7', unlocked: 5, progress: 100 }, { id: '99', unlocked: 0, progress: 0 }])
  assert.equal(all.length, 56)
  assert.deepEqual(all.slice(0, 3).map(item => item.id), ['7', '34', '1'])
  state.config = { theme: { preset: 'ember', colors: {} } }
  ensurePlayers()
  state.records = { [activePlayer().id]: { stats: {}, saves: 0, achievements: [{ id: '7', unlocked: 5, progress: 100 }, { id: '34', unlocked: 0, progress: 78 }] } }
  await setLanguage('pl', null)
  const html = renderList()
  await setLanguage('en', null)
  assert.match(html, /Trust.*Ukończ misję Breakfast Run/s)
  assert.match(html, /Odkryj 100 pojazdów/)
  assert.doesNotMatch(html, /Paradise Lost|rozdział 4/)
  assert.match(html, /<b>1<\/b> \/ 55 · 10 G/)
})
