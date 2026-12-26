import assert from 'node:assert/strict'
import test from 'node:test'
import { readFileSync } from 'node:fs'
import { runInNewContext } from 'node:vm'
import ts from 'typescript'
import { launcherScript, statements } from './launcher-source.mjs'
import { outputSize, parseResolution, renderDimensions } from '../src/controls.ts'

test('a typed resolution is taken in the ways people write it and refused outside the range', () => {
  for (const text of ['1600x900', '1600X900', ' 1600 x 900 ', '1600×900', '1600*900', '1600 900', '1601x901']) assert.equal(parseResolution(text), '1600x900', text)
  for (const [text, size] of [['640x360', '640x360'], ['7680x4320', '7680x4320'], ['1440x1080', '1440x1080'], ['7680x1920', '7680x1920']]) assert.equal(parseResolution(text), size)
  for (const text of ['', 'abc', '1600', '1600x', '638x400', '7690x4320', '3840x4330', '900x1600', '1600x398', '1600x900x2', '-1600x900']) assert.equal(parseResolution(text), undefined, text)
})

test('the typed size is what the previews use', () => {
  assert.equal(outputSize('series-s', '1600x900'), '1600x900')
  assert.equal(renderDimensions('series-s', '1600x900', 'quality', 'fsr', false), '1072×608')
})

function fixture(resolution, customResolution = false) {
  const names = ['handleLaunchInput', 'handleCustomResolution', 'renderTitleSettingRow', 'formatChoiceLabel']
  const nodes = statements.filter(node => ts.isFunctionDeclaration(node) && names.includes(node.name?.text) ||
    ts.isVariableStatement(node) && node.declarationList.declarations[0].name.getText() === 'TITLE_CASE')
  const t = (text, ...args) => text.replace(/\{(\d+)\}/g, (_, i) => args[i])
  const app = { HTMLInputElement: class {}, t, tx: t, esc: String, icons: {}, config: { launch: { resolution } }, customResolution, launchFields: [], saved: [], notices: [], redraws: 0,
    parseResolution, isLaunchModified: () => false, getFieldDimState: () => ({}), friendlyDescriptions: {}, isSeriesS: () => true, nativeAvailable: () => true,
    hdrSliderFields: [], neuralSliderFields: [], percentageKeys: new Set(), titleSwitchOff: {}, segmentedTitleControls: {}, isBinarySwitchDef: () => false,
    defaultResolutionLabel: () => 'Auto', settingValue: () => 'default', document: { getElementById: () => ({ focus() { app.focused = true } }) },
    refreshSettingsViewPreservingFocus() { app.redraws++ }, setNotice: text => app.notices.push(text), setLaunchOptionValue: (key, value) => app.saved.push([key, value]) }
  runInNewContext(launcherScript(nodes.map(node => node.getText().replace(/^export /, '')).join('\n')), app)
  return app
}
const def = { key: 'resolution', label: 'Resolution', launchOnly: true, choices: ['1920x1080', '1280x720'] }

test('Custom… opens a field, saves nothing, and a listed size closes it', () => {
  const app = fixture('1920x1080')
  assert.doesNotMatch(app.renderTitleSettingRow(def), /data-custom-resolution/)
  app.handleLaunchInput({ value: 'custom', reportValidity: () => true }, 'resolution')
  assert.equal(app.customResolution, true)
  assert.equal(app.focused, true)
  assert.deepEqual(app.saved, [])
  const row = app.renderTitleSettingRow(def)
  assert.match(row, /value="custom" selected/)
  assert.match(row, /data-custom-resolution/)
  app.handleLaunchInput({ value: '1280x720', reportValidity: () => true }, 'resolution')
  assert.equal(app.customResolution, false)
})

test('a typed size is saved, a wrong one is explained and not saved', () => {
  const app = fixture('1920x1080', true)
  const input = value => ({ value, attributes: {}, setAttribute(k, v) { this.attributes[k] = v }, removeAttribute(k) { delete this.attributes[k] } })
  const wrong = input('5x5')
  app.handleCustomResolution(wrong)
  assert.equal(wrong.attributes['aria-invalid'], 'true')
  assert.equal(app.notices.length, 1)
  assert.deepEqual(app.saved, [])
  app.handleCustomResolution(input('1600 x 900'))
  assert.equal(app.saved.join(), 'resolution,1600x900')
})

test('a saved custom size stays picked and in its field', () => {
  const row = fixture('1600x900').renderTitleSettingRow(def)
  assert.match(row, /value="custom" selected>Custom \(1600×900\)/)
  assert.match(row, /data-custom-resolution[^>]*value="1600x900"/)
})

test('every language has the texts', () => {
  const pl = readFileSync(new URL('../src/locales/pl.ts', import.meta.url), 'utf8')
  assert.match(pl, /"Custom…": "Własna…"/)
})
