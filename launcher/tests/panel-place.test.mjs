import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import ts from 'typescript'

const file = new URL('../src/pages/settings/panel-place.ts', import.meta.url)
const values = {}
const source = readFileSync(file, 'utf8').replace(/^import .*$/gm, '')
const js = ts.transpileModule(source, { compilerOptions: { module: 'ESNext', target: 'ES2022' } }).outputText
const { panelPlace, placeSettings, panelBox } = await import('data:text/javascript,' + encodeURIComponent(
  `const settingValue = key => globalThis.panelValues[key] ?? 'default'\n${js}`))
globalThis.panelValues = values

test('a place near a corner is the corner, any other is Custom', () => {
  assert.deepEqual(placeSettings([2, 1]), { panel_position: 'default' })
  assert.deepEqual(placeSettings([98, 0]), { panel_position: 'top-right' })
  assert.deepEqual(placeSettings([0, 99]), { panel_position: 'bottom-left' })
  assert.deepEqual(placeSettings([100, 97]), { panel_position: 'bottom-right' })
  assert.deepEqual(placeSettings([50.4, 3]), { panel_position: 'custom', panel_x: '50%', panel_y: '0%' })
})

test('the saved place comes back', () => {
  assert.deepEqual(panelPlace(), [0, 0])
  values.panel_position = 'bottom-right'
  assert.deepEqual(panelPlace(), [100, 100])
  Object.assign(values, placeSettings([37, 62]))
  assert.deepEqual(panelPlace(), [37, 62])
})

test('the box is the size the game draws: fit.rs at 100% and with its smallest text', () => {
  const box = panelBox(1920, 1080, [290, 120], 100)
  assert.equal(box.inset, 17)
  assert.equal(Math.round(box.width), 278)
  assert.equal(Math.round(panelBox(1280, 720, [290, 120], 75).width), 177)
  assert.ok(panelBox(1920, 1080, [316, 550], 200).freeY >= 0)
})
