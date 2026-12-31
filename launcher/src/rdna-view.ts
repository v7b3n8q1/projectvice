// vodka-rdna's own views in the upstream layout: the graphics tier cards,
// the driver notice, custom environment variables and script hooks.
// Pure renderers; src/rdna.ts holds their actions.
import { icons } from './controls'
import { t } from './i18n'
import { state } from './state'
import type { TierSpec } from './types'
import { esc } from './ui'
import { isDriverBlocked } from './rdna-lock'

const tx = (source: string, ...args: (string | number)[]) => esc(t(source, ...args))

/** Set while a tier change is saved. */
export const presetUi = { applying: false }

function tiers(): TierSpec[] {
  return state.boot?.presets ?? []
}

export function activeTierId(): string {
  return state.config.launch.graphicsPreset || state.hardware?.maxPreset || 'low'
}

export function displayToken(value: string): string {
  return value === 'default' ? 'Default' : value.charAt(0).toUpperCase() + value.slice(1)
}

/** ProjectVice has one set of presets. vodka-rdna's hardware tiers are not shown as a second one; while a
 *  configuration still holds the graphics rows to its tier, this says so and offers to unlock them. */
export function renderGraphicsLock(): string {
  if (!tiers().length || state.config.launch.graphicsOverride) return ''
  const pending = presetUi.applying || state.hardwarePending || !state.settingsLoaded
  return `<div class="pv-lock" role="note"><span>${icons.warn}${tx('Graphics settings are locked to what suits your PC.')}</span>
    <button type="button" class="btn sm" data-action="graphics-override"${pending ? ' disabled' : ''}>${tx('Unlock settings')}</button></div>`
}

/** The Play page's notice while the Radeon driver is older than the verified release. */
export function renderDriverBlockedBanner(): string {
  if (!isDriverBlocked()) return ''
  const hw = state.hardware!
  const detected = hw.amdDriver ? `Adrenalin ${hw.amdDriver}` : t('Unknown')
  return `<div class="callout driver-block-banner" role="alert">
    <div class="callout-body">
      <span class="callout-icon">${icons.warn}</span>
      <p class="callout-text"><strong>${tx('AMD Driver Update Required (Adrenalin {0}+)', hw.minAmdDriver ?? '')}</strong>
        ${tx('Detected: {0}. Launching is blocked until you update to AMD Adrenalin {1} or newer (cannot be bypassed by Override).', detected, hw.minAmdDriver ?? '')}</p>
    </div>
    <div class="callout-actions">
      <button type="button" class="btn sm primary" data-action="open-link" data-link="amd-driver">${icons.download}<span>${tx('Get Latest AMD Driver')}</span></button>
    </div>
  </div>`
}

/** Common debugging and workaround switches, each with its exact value. */
export const diagnosticPresets: { key: string; value: string; label: string; description: string }[] = [
  { key: 'LARP_D3D12_DRED', value: '1', label: 'DRED Breadcrumbs', description: 'Records GPU command progress and memory faults to help diagnose crashes. Can significantly reduce performance.' },
  { key: 'LARP_D3D12_DRED', value: 'hw', label: 'DRED Page Faults', description: 'Collects GPU memory-fault details without full command tracing. A lighter alternative to breadcrumbs; choose one DRED mode.' },
  { key: 'LARP_D3D12_DEBUG', value: '1', label: 'D3D12 Debug', description: 'Enables the Direct3D 12 debug layer, when available, to report graphics API errors. Use for troubleshooting, not normal play.' },
  { key: 'LARP_AMD_FAST_FP', value: '0', label: 'Disable Fast-FP', description: 'Forces stricter floating-point math on AMD GPUs. Use to investigate rendering issues; can cause hangs or artifacts on RX 9000 cards.' },
  { key: 'LARP_KILLS_GO_ON', value: '0', label: 'Disable Kills-Go-On', description: 'Reverts an AMD shader workaround that keeps discarded pixel lanes running. May help GPU crashes, but can bring back jagged foliage edges.' },
]

/** The variable that holds the rate in heavy places (`larp-gpu` `hold.rs`); unset or 0: off. */
export const HOLD_RATE = 'LARP_HOLD_RATE'

/** Graphics → Detail: the rate held in heavy places. A rate typed under Diagnostics is offered too. */
export function renderHoldRate(): string {
  const set = state.config.launch.customEnv?.[HOLD_RATE] ?? ''
  const current = set === '0' ? '' : set
  const rates = ['30', '40', '60']
  const typed = current && !rates.includes(current) ? [current] : []
  const options: [string, string][] = [['', t('Off')], ...[...rates, ...typed].map((rate): [string, string] => [rate, t('{0} FPS', rate)])]
  return `<div class="setting-row" data-row-key="holdRate">
    <div class="setting-info">
      <div class="setting-label-row"><span class="setting-label">${tx('Hold the frame rate in heavy places')}</span></div>
      <p class="setting-desc">${tx('Where the rate falls under the chosen one, the draw distance gets shorter step by step and fewer people and cars appear. All of it comes back when the place gets lighter. Small things and their shadows may then come into view later.')}</p>
    </div>
    <div class="setting-control-cell">
      <select class="select-native" data-hold-rate aria-label="${tx('Hold the frame rate in heavy places')}"${state.updateInstalling ? ' disabled' : ''}>
        ${options.map(([value, label]) => `<option value="${esc(value)}"${value === current ? ' selected' : ''}>${esc(label)}</option>`).join('')}
      </select>
    </div>
  </div>`
}

/** The Advanced → Diagnostics rows: presets, the variables set, and a new one. */
export function renderCustomEnv(): string {
  const env = state.config.launch.customEnv ?? {}
  const entries = Object.entries(env).sort(([a], [b]) => a.localeCompare(b))
  const disabled = state.updateInstalling ? ' disabled' : ''
  const presets = diagnosticPresets.map(preset => {
    const active = env[preset.key] === preset.value
    const id = `env-preset-${preset.key}-${preset.value}`
    return `<div class="env-preset-row">
      <button type="button" class="btn sm env-preset${active ? ' primary' : ''}" data-env-preset-key="${esc(preset.key)}"
        data-env-preset-val="${esc(preset.value)}" aria-pressed="${active}" aria-describedby="${esc(id)}"${disabled}>
        <span>${tx(preset.label)}</span><code class="env-preset-key" dir="ltr">${esc(preset.key)}=${esc(preset.value)}</code>
      </button>
      <p class="setting-desc" id="${esc(id)}">${tx(preset.description)}</p>
    </div>`
  }).join('')
  const rows = entries.map(([key, value]) => `<div class="setting-row" data-row-key="customEnv-${esc(key)}">
      <div class="setting-info"><div class="setting-label-row"><code class="setting-label" dir="ltr">${esc(key)}</code></div></div>
      <div class="setting-control-cell env-value">
        <input type="text" class="input" data-env-val="${esc(key)}" value="${esc(value)}" spellcheck="false" autocomplete="off" aria-label="${esc(key)}" dir="ltr"${disabled}>
        <button type="button" class="btn sm ghost" data-env-remove="${esc(key)}" aria-label="${tx('Remove {0}', key)}" title="${tx('Remove {0}', key)}"${disabled}>${icons.close}</button>
      </div>
    </div>`).join('')
  return `<div class="flat-rows">
    <div class="setting-row env-presets-row" data-row-key="customEnv">
      <div class="setting-info">
        <div class="setting-label-row"><span class="setting-label">${tx('Quick Diagnostic Presets')}</span></div>
        <p class="setting-desc">${tx('Click to toggle common debugging and workaround flags passed to ProjectVice.exe on launch.')}</p>
      </div>
      <div class="setting-control-cell env-preset-grid">${presets}</div>
    </div>
    ${rows}
    <div class="setting-row" data-row-key="customEnvAdd">
      <div class="setting-info">
        <div class="setting-label-row"><span class="setting-label">${tx('Add Variable')}</span></div>
        <p class="setting-desc">${tx('Overrides launcher defaults when set (e.g. LARP_D3D12_DRED = 1).')}</p>
      </div>
      <div class="setting-control-cell env-value">
        <input type="text" class="input" id="custom-env-key" placeholder="LARP_D3D12_DRED" spellcheck="false" autocomplete="off" aria-label="${tx('Variable name')}" dir="ltr"${disabled}>
        <input type="text" class="input" id="custom-env-val" placeholder="1" spellcheck="false" autocomplete="off" aria-label="${tx('Variable value')}" dir="ltr"${disabled}>
        <button type="button" class="btn sm primary" data-action="add-custom-env"${disabled}>${tx('+ Add')}</button>
      </div>
    </div>
  </div>`
}


/* ---------------------------------------------------------------------------
 * Neural rendering on AMD cards (`nr.rs`)
 * ------------------------------------------------------------------------- */

/** The library and model row of Settings → Graphics → Neural rendering. */
export function renderNeuralModel(): string {
  const pkg = state.packages.find(item => item.id === 'nr')
  const nr = state.nrStatus
  const busy = state.runtimeBusy || !!state.runtimeAuto?.active || !!state.process?.active || state.updateInstalling
  const library = nr?.outdated || pkg?.mismatched.length
    ? t('Library made for another core (ABI {0}, needs {1}): update the NR package.', nr?.abi ?? '?', nr?.expectedAbi ?? 3)
    : nr?.library || pkg?.status === 'Verified'
      ? t('Library installed (vodka_nr.dll in the nr folder).')
      : t('Library not installed.')
  const installLabel = nr?.library ? t('Update NR package') : t('Install NR package')
  const libraryOk = !!nr?.library && !nr.outdated
  const model = nr?.model
    ? t('Model ready ({0}).', 'dlssnr-amd')
    : t('No model yet: extract it from your own nvngx_dlssnr.dll ({0}).', (nr?.supportedDlls ?? ['310.9.16', '310.8.0']).join(t(' or ')))
  return `<div class="setting-row" data-row-key="neuralModel">
    <div class="setting-info">
      <div class="setting-label-row"><span class="setting-label">${tx('Neural rendering files')}</span></div>
      <p class="setting-desc">${esc(library)}</p>
      <p class="setting-desc">${esc(model)}</p>
      ${nr?.customFolder ? `<p class="setting-desc" dir="ltr">LARP_NR_PATH: ${esc(nr.folder)}</p>` : ''}
    </div>
    <div class="setting-control-cell env-value">
      ${libraryOk && pkg?.status === 'Verified' ? '' : `<button type="button" class="btn sm${libraryOk ? '' : ' primary'}" data-runtime="nr"${busy || !pkg ? ' disabled' : ''}>${icons.download}<span>${esc(installLabel)}</span></button>`}
      <button type="button" class="btn sm" data-action="nr-extract"${busy || !nr?.extractor ? ' disabled' : ''}
        title="${tx('Runs dlssnr_extract_model.exe on the nvngx_dlssnr.dll you pick. Nothing of NVIDIA\'s is downloaded.')}">${icons.upload}<span>${tx('Extract model from nvngx_dlssnr.dll…')}</span></button>
    </div>
  </div>`
}

/** Returns the neural rendering look settings to the network's own. */
export function renderNeuralReset(): string {
  return `<div class="setting-row" data-row-key="neuralReset">
    <div class="setting-info"><div class="setting-label-row"><span class="setting-label">${tx('Reset look')}</span></div>
      <p class="setting-desc">${tx('Style, intensity, local structure and tone, and the skin mask back to the network\'s own.')}</p></div>
    <div class="setting-control-cell"><button type="button" class="btn sm" data-action="neural-reset"${state.settingsLoaded ? '' : ' disabled'}>${icons.revert}<span>${tx('Reset look')}</span></button></div>
  </div>`
}
