// "Radeon RX 6000" look preset, shown on RDNA 2 cards only. Run once from the source root.
import { readFileSync, writeFileSync, readdirSync } from 'node:fs'
const ed = (f, ...rs) => { let s = readFileSync(f, 'utf8'); const nl = s.includes('\r\n'); s = s.replaceAll('\r\n', '\n'); for (const [a, b] of rs) { const n = s.split(a).length - 1; if (n !== 1) throw new Error(`${f}: ${n}x ${a.slice(0, 80)}`); s = s.replace(a, () => b) } writeFileSync(f, nl ? s.replaceAll('\n', '\r\n') : s) }
const L = 'launcher/src/'
ed(L + 'graphics-presets.ts',
[`// Adapted from recompdev/tequila`, `// Measured on an RX 6600 at 1080p: XeSS Quality for the picture, the console's detail raised where
// the card did not pay for it, and the rate made up by XeSS frame generation. FSR stands in without XeSS.
const rdna2Detail: Values = {
  subsurface_scatter_quality: 'high',
  ped_max_texture_quality: 'high',
  hair_simulation_quality: 'high',
  lighting_quality: 'high',
  directional_shadow_quality: 'high',
  shadow_soft_shadows: 'high',
  alpha_transmission: 'high',
  pom_quality: 'high',
  decal_quality: 'high',
  particle_quality: 'high',
}
const rdna2Look: Values = {
  ...rdna2Detail,
  upscaler: 'xess', upscaler_mode: 'quality', upscaler_sharpening: '0.6',
  frame_generator: 'xess', frame_generation: '2x', frame_rate: '30',
  texture_detail: '1 level down', draw_scale: '100%', lod_scale: '1',
  crowd_density: '50%', traffic_density: '50%',
  motion_blur: 'off', depth_of_field: 'on', vignette: 'on',
}

export function isRdna2(): boolean {
  return state.hardware?.arch === 'rdna2'
}

// Adapted from recompdev/tequila`],
[`  return profiles.map(profile => {`, `  const rdna2 = isRdna2()
  const tiers: (GraphicsPreset & typeof profiles[number])[] = profiles.map(profile => {`],
[`    for (const key of pins) delete settings[key]
    return { ...profile, launch: fg.launch, settings }
  })
}`, `    // The look preset's detail goes with it: a value of its own left behind would cost the next one.
    if (rdna2) for (const [key, value] of Object.entries(rdna2Detail)) if (settingValue(key) === value) settings[key] = 'default'
    for (const key of pins) delete settings[key]
    return { ...profile, launch: fg.launch, settings }
  })
  if (rdna2) {
    const settings = { ...rdna2Look }
    for (const key of pins) delete settings[key]
    tiers.push({ id: 'rdna2', label: 'Radeon RX 6000', mode: 'quality', draw: '100%', density: '50%',
      hint: 'Best looks for RX 6000 cards: sharp faces, skin, shadows and light. XeSS 2x makes up the frame rate.',
      launch: { console: 'series-s' }, settings })
  }
  return tiers
}`],
[`  const pro = activeConsoleProfile() === 'ps5-pro'
  return [...state.definitions.values()]
    .filter(({ advanced, key }) => advanced && settingValue(key) !== 'default' && !(pro && settingValue(key) === proDetail[key]))`,
`  const pro = activeConsoleProfile() === 'ps5-pro'
  const rdna2 = isRdna2()
  return [...state.definitions.values()]
    .filter(({ advanced, key }) => advanced && settingValue(key) !== 'default' && !(pro && settingValue(key) === proDetail[key]) &&
      !(rdna2 && settingValue(key) === rdna2Look[key]))`])
ed(L + 'pages/settings/graphics-top.ts', [`  const levels = ['max-fps', 'performance', 'balanced', 'quality']`, `  const levels = presets.map(item => item.id)`])
const hint = 'Best looks for RX 6000 cards: sharp faces, skin, shadows and light. XeSS 2x makes up the frame rate.'
const words = {
  pl: 'Najlepszy wygląd na kartach RX 6000: ostre twarze, skóra, cienie i światło. Płynność uzupełnia XeSS 2x.',
  de: 'Beste Optik für RX-6000-Karten: scharfe Gesichter, Haut, Schatten und Licht. XeSS 2x gleicht die Bildrate aus.',
  es: 'El mejor aspecto para tarjetas RX 6000: caras, piel, sombras y luz nítidas. XeSS 2x compensa los FPS.',
  fr: 'Le plus beau rendu pour les cartes RX 6000 : visages, peau, ombres et lumière nets. XeSS 2x compense la fluidité.',
  it: 'Il miglior aspetto per le schede RX 6000: volti, pelle, ombre e luci nitidi. XeSS 2x compensa gli FPS.',
  'pt-BR': 'O melhor visual para placas RX 6000: rostos, pele, sombras e luz nítidos. O XeSS 2x compensa os FPS.',
  ru: 'Лучшая картинка для карт RX 6000: чёткие лица, кожа, тени и свет. Плавность добирает XeSS 2x.',
  tr: 'RX 6000 kartlar için en iyi görüntü: net yüzler, cilt, gölgeler ve ışık. Akıcılığı XeSS 2x tamamlar.',
  ja: 'RX 6000 向けの最高画質: 顔、肌、影、光がくっきり。フレームレートは XeSS 2x で補います。',
  ko: 'RX 6000 카드에 맞춘 최고 화질: 선명한 얼굴, 피부, 그림자와 빛. 프레임은 XeSS 2x로 보완합니다.',
  ar: 'أفضل مظهر لبطاقات RX 6000: وجوه وبشرة وظلال وإضاءة واضحة. يعوّض XeSS 2x معدل الإطارات.',
  'zh-CN': '适合 RX 6000 显卡的最佳画质：清晰的面部、皮肤、阴影和光照。帧率由 XeSS 2x 补足。',
  'zh-TW': '適合 RX 6000 顯示卡的最佳畫質：清晰的臉部、皮膚、陰影和光照。幀率由 XeSS 2x 補足。',
}
for (const file of readdirSync(L + 'locales')) {
  const id = file.replace('.ts', ''); if (!words[id]) throw new Error('no words: ' + file)
  let s = readFileSync(L + 'locales/' + file, 'utf8')
  const line = s.split('\n').find(l => l.includes('"Full draw distance, crowds, and sharp upscaling.":'))
  s = s.replace(line, () => `${line}\n  ${JSON.stringify(hint)}: ${JSON.stringify(words[id])},\n  "Radeon RX 6000": "Radeon RX 6000",`)
  writeFileSync(L + 'locales/' + file, s)
}
