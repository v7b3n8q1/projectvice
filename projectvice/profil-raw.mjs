// The "RAW" preset (best picture, every card) in place of the "Radeon RX 6000" one, and the version menu without its credits line. Run once from the source root.
import { readFileSync, writeFileSync, readdirSync } from 'node:fs'
const ed = (f, ...rs) => { let s = readFileSync(f, 'utf8'); const nl = s.includes('\r\n'); s = s.replaceAll('\r\n', '\n'); for (const [a, b] of rs) { const n = s.split(a).length - 1; if (n !== 1) throw new Error(`${f}: ${n}x ${a.slice(0, 80)}`); s = s.replace(a, () => b) } writeFileSync(f, nl ? s.replaceAll('\n', '\r\n') : s) }
const L = 'launcher/src/'
let g = readFileSync(L + 'graphics-presets.ts', 'utf8').replaceAll('\r\n', '\n')
const a = g.indexOf('// Measured on an RX 6600'), b = g.indexOf('// Adapted from recompdev/tequila'); if (a < 0 || b < a) throw new Error('profil')
const crlf = readFileSync(L + 'graphics-presets.ts', 'utf8').includes('\r\n')
g = g.slice(0, a) + `// RAW: the best picture. Frame generation makes up the rate. Ultra stays out where it breaks the picture
// (the engine holds global illumination, trees and light through thin surfaces for that), and so do the
// Pro profile's settings that need its 12 GB.
const rawDetail: Values = {
  subsurface_scatter_quality: 'high',
  ped_max_texture_quality: 'high',
  ped_prop_max_texture_quality: 'high',
  hair_simulation_quality: 'high',
  lighting_quality: 'high',
  global_illumination_quality: 'high',
  reflection_quality: 'high',
  mirror_quality: 'high',
  directional_shadow_quality: 'high',
  local_shadow_quality: 'high',
  shadow_soft_shadows: 'high',
  shadow_grass_shadows: 'high',
  shadow_alpha_shadow_quality: 'high',
  alpha_transmission: 'high',
  volumetrics_quality: 'high',
  water_quality: 'high',
  water_lighting_quality: 'high',
  pom_quality: 'high',
  decal_quality: 'high',
  particle_quality: 'high',
}

function rawLook(): Values {
  const nvidia = isNvidiaGpu()
  return {
    ...rawDetail,
    upscaler: nvidia ? 'dlss' : 'xess', upscaler_mode: 'ultra quality', upscaler_sharpening: '0.6',
    ...(nvidia ? smartFrameGeneration().settings : { frame_generator: 'xess', frame_generation: '2x' }),
    frame_rate: '30', texture_detail: 'full', draw_scale: '100%', lod_scale: '1',
    crowd_density: '75%', traffic_density: '75%',
    motion_blur: 'off', depth_of_field: 'on', vignette: 'on',
  }
}

// RAW's detail is the player's while most of it is set, as with the Pro profile below.
function rawDetailSet(): boolean {
  const entries = Object.entries(rawDetail)
  return activeConsoleProfile() !== 'ps5-pro' &&
    entries.filter(([key, value]) => settingValue(key) === value).length > entries.length / 2
}

` + g.slice(b)
writeFileSync(L + 'graphics-presets.ts', crlf ? g.replaceAll('\n', '\r\n') : g)
ed(L + 'graphics-presets.ts',
["  const rdna2 = isRdna2()\n  const tiers:", "  const detailSet = rawDetailSet()\n  const tiers:"],
["    // The look preset's detail goes with it: a value of its own left behind would cost the next one.\n    if (rdna2) for (const [key, value] of Object.entries(rdna2Detail))", "    // RAW's detail goes with it: a value of its own left behind would cost the next one.\n    if (detailSet) for (const [key, value] of Object.entries(rawDetail))"],
[g.slice(g.indexOf("  if (rdna2) {\n"), g.indexOf("  return tiers\n")), `  const settings = rawLook()
  for (const key of pins) delete settings[key]
  tiers.push({ id: 'raw', label: 'RAW', mode: 'ultra quality', draw: '100%', density: '75%',
    hint: 'The best picture: full textures, high detail in everything, sharpest upscaling. Lowest FPS; frame generation makes up for it.',
    launch: fg.launch, settings })
`],
["  const rdna2 = isRdna2()\n  return [", "  const raw = rawDetailSet() ? rawLook() : {}\n  return ["],
["      !(rdna2 && settingValue(key) === rdna2Look[key]))", "      settingValue(key) !== raw[key])"])
ed(L + 'updates.ts', ["GPL-3.0.')}</p>\n      <p>${tx('Built on vodka-rdna by VGLALALA, VODKA by skuza and LarpCity.')}</p>` : `", "GPL-3.0.')}</p>` : `"])
const H = 'The best picture: full textures, high detail in everything, sharpest upscaling. Lowest FPS; frame generation makes up for it.'
const T = { ar: 'أفضل صورة: خامات كاملة وتفاصيل عالية في كل شيء وأوضح رفع للدقة. أقل عدد إطارات، ويعوّضه توليد الإطارات.', de: 'Das beste Bild: volle Texturen, überall hohe Details, schärfstes Upscaling. Niedrigste FPS; Frame-Generierung gleicht es aus.', es: 'La mejor imagen: texturas completas, detalle alto en todo y el reescalado más nítido. Menos FPS; la generación de fotogramas lo compensa.', fr: 'La plus belle image : textures complètes, détails élevés partout, mise à l’échelle la plus nette. FPS les plus bas ; la génération d’images compense.', it: 'La migliore immagine: texture complete, dettagli alti ovunque, upscaling più nitido. FPS più bassi; la generazione dei fotogrammi compensa.', ja: '最高の画質: テクスチャ最大、すべて高詳細、最も鮮明なアップスケール。FPS は最も低く、フレーム生成で補います。', ko: '최고의 화질: 전체 텍스처, 모든 항목 높음, 가장 선명한 업스케일링. FPS는 가장 낮으며 프레임 생성으로 보완합니다.', pl: 'Najlepszy obraz: pełne tekstury, wysokie detale wszędzie, najostrzejsze skalowanie. Najmniej FPS, płynność nadrabia generowanie klatek.', 'pt-BR': 'A melhor imagem: texturas completas, detalhes altos em tudo, upscaling mais nítido. Menor FPS; a geração de quadros compensa.', ru: 'Лучшая картинка: полные текстуры, высокая детализация везде, самый чёткий апскейлинг. Меньше всего FPS, плавность даёт генерация кадров.', tr: 'En iyi görüntü: tam dokular, her şeyde yüksek ayrıntı, en net ölçekleme. En düşük FPS; kare üretimi bunu telafi eder.', 'zh-CN': '最佳画质：完整纹理、全部高细节、最清晰的超分辨率。帧率最低，由帧生成弥补。', 'zh-TW': '最佳畫質：完整紋理、全部高細節、最清晰的升頻。影格率最低，由影格生成彌補。' }
for (const f of readdirSync(L + 'locales')) {
  const id = f.slice(0, -3), p = L + 'locales/' + f; let s = readFileSync(p, 'utf8'); const nl = s.includes('\r\n') ? '\r\n' : '\n'
  if (!s.includes('"Radeon RX 6000":')) { console.log('bez zmian', f); continue } if (!T[id]) throw new Error(f)
  s = s.split(nl).filter(l => !l.startsWith('  "Radeon RX 6000":') && !l.startsWith('  "Built on vodka-rdna by VGLALALA, VODKA')).map(l => l.startsWith('  "Best looks for RX 6000 cards') ? `  ${JSON.stringify(H)}: ${JSON.stringify(T[id])},${nl}  "RAW": "RAW",` : l).join(nl)
  writeFileSync(p, s)
}
