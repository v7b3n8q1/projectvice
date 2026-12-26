// ProjectVice 0.1.0, launcher: RAW gone, "Match my PC" in its place, the pages in a narrow rail and Play at the top
import fs from 'fs'
const D='launcher/src/'
const rd=f=>{const s=fs.readFileSync(f,'utf8');return[s.replace(/\r\n/g,'\n'),s.includes('\r\n')]},wr=(f,s,c)=>fs.writeFileSync(f,c?s.replace(/\n/g,'\r\n'):s)
const ed=(f,ps)=>{let[s,c]=rd(f);for(const [a,b] of ps){if(s.split(a).length!==2)throw Error(f+' x'+(s.split(a).length-1)+': '+a.slice(0,90));s=s.replace(a,()=>b)}wr(f,s,c)}
const cut=(f,from,to,put)=>{let[s,c]=rd(f);const i=s.indexOf(from),j=s.indexOf(to,i);if(i<0||j<0)throw Error(f+': '+from);s=s.slice(0,i)+put+s.slice(j);wr(f,s,c)}
cut(D+'graphics-presets.ts','// RAW: the best picture.','// Adapted from recompdev/tequila',`// Light detail for a card with under 11 GB: what ray tracing, shadows and reflections add is what fills such a card in
// the dense city, not textures or crowds. Played for half an hour there on an RX 6600 at a steady rate.
const lightDetail: Values = {
  bvh_quality: 'low',
  rt_directional_shadows: 'low',
  rt_local_shadows: 'low',
  rt_dynamic_shadows: 'off',
  directional_shadow_quality: 'low',
  local_shadow_quality: 'low',
  shadow_grass_shadows: 'low',
  shadow_particle_shadows: 'off',
  reflection_quality: 'low',
  water_reflection_ssr: 'off',
  water_simulation_quality: 'low',
  volumetrics_quality: 'low',
  volumetrics_lighting_quality: 'low',
  particle_quality: 'low',
  decal_quality: 'low',
  imposter_quality: 'medium',
  tree_quality: 'medium',
  hair_simulation_quality: 'medium',
  vehicle_hd_count: '3',
}

const gib = (bytes: number | null | undefined) => (bytes ?? 0) / 2 ** 30

/** The settings that suit this PC, by its card, memory, processor and screen. */
export function matchedPreset(): GraphicsPreset {
  const hw = state.hardware
  const vram = gib(hw?.vramBytes), ram = gib(hw?.ramBytes)
  const nvidia = isNvidiaGpu()
  const rdna2 = hw?.arch === 'rdna2'
  const tall = (hw?.displayHeight ?? 1080) >= 1440
  // An unknown card is treated as a small one.
  const size = vram >= 15 ? 'large' : vram >= 11 ? 'medium' : vram >= 7 ? 'small' : 'tiny'
  const light = size === 'small' || size === 'tiny'
  const slowCpu = hw?.cpu ? hw.cpu.tier === 'low' : (hw?.logicalCores ?? 12) < 10
  const crowd = slowCpu || size === 'tiny' ? '50%' : light ? '75%' : '100%'
  const fg = smartFrameGeneration(size !== 'tiny')
  const settings: Values = {
    ...fg.settings,
    upscaler: nvidia ? 'dlss' : 'fsr',
    upscaler_mode: size === 'tiny' ? 'performance' : size === 'small' ? 'balanced' : 'quality',
    fsr_version: rdna2 && size === 'small' ? '4' : 'default',
    texture_detail: size === 'tiny' ? '2 levels down' : ram > 0 && ram < 15 ? '1 level down' : 'full',
    draw_scale: size === 'tiny' ? '60%' : size === 'small' ? '90%' : '100%',
    lod_scale: 'default', grass_lod: 'default', small_cull_threshold: 'default',
    crowd_density: crowd, traffic_density: crowd,
    // An even 30, doubled by frame generation, where the card cannot hold more.
    frame_rate: size === 'tiny' || (rdna2 && size === 'small') ? '30' : '60',
    ...Object.fromEntries(Object.entries(lightDetail).map(([key, value]) => [key, light ? value : 'default'])),
  }
  // Auto picks XeSS where it is installed, else FSR.
  if (!nvidia && settings.frame_generator) settings.frame_generator = 'default'
  for (const key of presetOverrides()) delete settings[key]
  return {
    launch: {
      ...fg.launch,
      console: size === 'large' && (ram === 0 || ram >= 24) ? 'series-x' : 'series-s',
      resolution: size === 'large' ? 'default' : size === 'medium' && tall ? '2560x1440' : '1920x1080',
      cardBudget: null, streamBudget: null, textureThinning: 'auto', graphicsOverride: true,
    },
    settings,
  }
}

/** Whether the light detail a match set still stands, most of it: another preset takes it along. */
function lightDetailSet(): boolean {
  const entries = Object.entries(lightDetail)
  return entries.filter(([key, value]) => settingValue(key) === value).length > entries.length / 2
}

`)
ed(D+'graphics-presets.ts',[
[`  const detailSet = rawDetailSet()
`,`  const detailSet = lightDetailSet()
`],
[`    // RAW's detail goes with it: a value of its own left behind would cost the next one.
    if (detailSet) for (const [key, value] of Object.entries(rawDetail)) if (settingValue(key) === value) settings[key] = 'default'
`,`    if (detailSet) for (const [key, value] of Object.entries(lightDetail)) if (settingValue(key) === value) settings[key] = 'default'
`],
[`  const settings = rawLook()
  for (const key of pins) delete settings[key]
  tiers.push({ id: 'raw', label: 'RAW', mode: 'ultra quality', draw: '100%', density: '75%',
    hint: 'The best picture: full textures, high detail in everything, sharpest upscaling. Lowest FPS; frame generation makes up for it.',
    launch: fg.launch, settings })
  return tiers`,`  return tiers`],
[`export function applyGraphicsPreset(id: string): void {
`,`export function applyMatch(): void {
  applyWithUndo(matchedPreset(), t('Settings matched to this PC'))
}

export function applyGraphicsPreset(id: string): void {
`],
[`  const raw = rawDetailSet() ? rawLook() : {}
`,`  const matched = lightDetailSet() ? matchedPreset().settings : {}
`],
[`      settingValue(key) !== raw[key])`,`      settingValue(key) !== matched[key])`],
])
ed(D+'pages/settings/graphics-top.ts',[
[`import { graphicsPresets, matchesPreset, presetHistory } from '../../graphics-presets'`,`import { graphicsPresets, matchedPreset, matchesPreset, presetHistory } from '../../graphics-presets'`],
[`import { compactGpuName, displayChoice, el, formatChoiceLabel, formatSliderReadout, replaceContent, settingValue, tx } from '../../render'`,`import { icons } from '../../controls'
import { compactGpuName, displayChoice, el, formatBytes, formatChoiceLabel, formatSliderReadout, replaceContent, settingValue, tx } from '../../render'`],
[`export function renderGraphicsTop(fit: ConfigFit): string {`,`/** What this PC has, and the button that picks the settings for it. */
function renderMatch(): string {
  const hw = state.hardware
  const pending = state.hardwarePending || !state.settingsLoaded || state.editingProfile
  const matched = !pending && matchesPreset(matchedPreset())
  const parts = [compactGpuName(hw?.gpu), hw?.vramBytes ? t('{0} VRAM', formatBytes(hw.vramBytes)) : '', hw?.cpu?.name ?? '',
    hw?.ramBytes ? t('{0} RAM', formatBytes(hw.ramBytes)) : ''].filter(Boolean)
  return \`<section class="match\${matched ? ' on' : ''}" aria-labelledby="match-title">
      <span class="match-icon" aria-hidden="true">\${matched ? icons.check : icons.chip}</span>
      <div><h2 id="match-title">\${matched ? tx('Settings matched to this PC') : tx('Match my PC')}</h2>
        <p>\${tx('Picks the settings that suit your graphics card, memory and processor. You can change them afterwards.')}</p>
        <p class="match-pc"><bdi>\${esc(parts.join(' · '))}</bdi></p></div>
      <button type="button" class="btn primary" id="match-pc" data-action="match-pc"\${pending || matched ? ' disabled' : ''}>\${matched ? tx('Matched') : tx('Match settings')}</button>
    </section>\`
}

export function renderGraphicsTop(fit: ConfigFit): string {`],
[`    \${renderGraphicsLock()}
    <div class="looks"`,`    \${renderMatch()}
    \${renderGraphicsLock()}
    <div class="looks"`],
])
ed(D+'shell.ts',[[`    case 'graphics-preset':`,`    case 'match-pc':
      applyMatch()
      break
    case 'graphics-preset':`]])
ed(D+'actionbar.ts',[
[`import { graphicsPresets, matchesPreset } from './graphics-presets'`,`import { graphicsPresets, matchedPreset, matchesPreset } from './graphics-presets'`],
[`[preset ? t(preset.label) : t('Custom'), graphicsSummary()]`,`[preset ? t(preset.label) : matchesPreset(matchedPreset()) ? t('Matched') : t('Custom'), graphicsSummary()]`]])
