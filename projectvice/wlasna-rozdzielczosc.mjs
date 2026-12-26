// A resolution typed by the player: the engine takes any even size larp-ultrawide's patches can show, the launcher gets a field for it. Run once from the source root.
import { readFileSync, writeFileSync, readdirSync } from 'node:fs'
const ed = (f, ...rs) => { let s = readFileSync(f, 'utf8'); const nl = s.includes('\r\n'); s = s.replaceAll('\r\n', '\n'); for (const [a, b] of rs) { const n = s.split(a).length - 1; if (n !== 1) throw new Error(`${f}: ${n}x ${a.slice(0, 90)}`); s = s.replace(a, () => b) } writeFileSync(f, nl ? s.replaceAll('\n', '\r\n') : s) }
const L = 'launcher/src/', G = 'crates/larp-game/src/settings.rs'
ed(G,
[`/// The size a \`LARP_RESOLUTION\`-style text names, if it is one of the
/// Resolution option's choices (case ignored, e.g. \`2560x1600\`).`, `/// The size a \`LARP_RESOLUTION\`-style text names (case ignored): one of the
/// Resolution option's choices (e.g. \`2560x1600\`), or a size of the player's
/// own that \`larp-ultrawide\`'s any-resolution patches can show: 640 to 7680
/// wide, 360 to 4320 high, both even, from 1:1 to 4:1.`],
[`        .find(|c| c.text.eq_ignore_ascii_case(text.trim()))
        .map(|c| size_of(c.value))
}`, `        .find(|c| c.text.eq_ignore_ascii_case(text.trim()))
        .map(|c| size_of(c.value))
        .or_else(|| {
            let text = text.trim().to_ascii_lowercase();
            let (w, h) = text.split_once('x')?;
            let (w, h) = (w.parse::<u32>().ok()?, h.parse::<u32>().ok()?);
            ((640..=7680).contains(&w)
                && (360..=4320).contains(&h)
                && w % 2 == 0
                && h % 2 == 0
                && w >= h
                && w <= 4 * h)
                .then_some((w, h))
        })
}`],
[`        assert_eq!(output_choice("3440x1441"), None);
    }`, `    }

    #[test]
    fn a_size_of_the_players_own_is_taken_inside_the_patches_range() {
        for (text, size) in [("1600x900", (1600, 900)), (" 1440X1080 ", (1440, 1080)), ("640x360", (640, 360)), ("7680x4320", (7680, 4320)), ("7680x1920", (7680, 1920))] {
            assert_eq!(output_choice(text), Some(size), "{text}");
            assert!(!title_lists(size.0, size.1));
        }
        for text in ["", "default", "3440x1441", "1601x900", "638x400", "7682x4320", "3840x4322", "900x1600", "1600x398", "1600", "1600x", "x900", "1600x900x2", "-1600x900", "1600.5x900"] {
            assert_eq!(output_choice(text), None, "{text}");
        }
    }`])
ed('crates/larp-hle/src/settings.rs', ["        // One of the title's sizes, by its text (`2560x1440`).\n        Target::OutputSize { .. } => s.choices.iter().find(|c| c.text.eq_ignore_ascii_case(text.trim())).map(|c| c.value),",
"        // A size by its text (`2560x1440`), the player's own too.\n        Target::OutputSize { .. } => larp_game::settings::output_choice(&text).map(|(w, h)| size(w, h)),"])
ed('launcher/src-tauri/src/settings.rs', ['pub use title::{Page, SETTINGS};', 'pub use title::{Page, SETTINGS, output_choice};'])
ed('launcher/src-tauri/src/config.rs', [`                || SETTINGS.iter().any(|def| {
                    def.key == "resolution"
                        && def
                            .choices
                            .iter()
                            .any(|choice| choice.text == options.resolution)
                }),`, `                || crate::settings::output_choice(&options.resolution)
                    .is_some_and(|(w, h)| options.resolution == format!("{w}x{h}")),`])
ed(L + 'state.ts', ["  tokensOpen = false\n", "  tokensOpen = false\n  /** Custom… is picked in the resolution list, with no size typed yet. */\n  customResolution = false\n"])
ed(L + 'controls.ts', ["// Same result as hardware::auto_output:", `// A size typed by the player, as the core takes it (larp-game settings.rs, output_choice). Odd sides are rounded down.
export function parseResolution(text: string): string | undefined {
  const match = /^\\s*(\\d{3,4})\\s*(?:[x×*,;:/]|\\s)\\s*(\\d{3,4})\\s*$/i.exec(text)
  if (!match) return undefined
  const [w, h] = match.slice(1).map(side => Math.floor(Number(side) / 2) * 2)
  return w >= 640 && w <= 7680 && h >= 360 && h <= 4320 && w >= h && w <= 4 * h ? \`\${w}x\${h}\` : undefined
}

// Same result as hardware::auto_output:`])
ed(L + 'render.ts',
["    const opts: [string, string][] = [\n      ['default', defaultLabel],\n      ...def.choices.map(choice => [choice, decoration?.choices[choice] ?? formatChoiceLabel(choice)] as [string, string]),\n    ]\n",
`    const opts: [string, string][] = [
      ['default', defaultLabel],
      ...def.choices.map(choice => [choice, decoration?.choices[choice] ?? formatChoiceLabel(choice)] as [string, string]),
    ]
    const own = isRes && current !== 'default' && !def.choices.includes(current)
    const typing = isRes && (own || state.customResolution)
    if (isRes) opts.push(['custom', own ? t('Custom ({0})', formatChoiceLabel(current)) : t('Custom…')])
    const picked = typing ? 'custom' : current
`],
["          ${opts.map(([v, l]) => `<option value=\"${esc(v)}\"${current === v ? ' selected' : ''}>${tx(l)}</option>`).join('')}\n        </select>\n        <span class=\"select-chevron\">${icons.chevron}</span>\n      </div>`\n  }\n\n  return `\n    <div class=\"setting-row ${modified ? 'is-modified' : ''} ${dim.disabled ? 'is-dimmed' : ''}\" data-row-key=\"${esc(def.key)}\">",
"          ${opts.map(([v, l]) => `<option value=\"${esc(v)}\"${picked === v ? ' selected' : ''}>${tx(l)}</option>`).join('')}\n        </select>\n        <span class=\"select-chevron\">${icons.chevron}</span>\n      </div>${typing ? `\n      <input type=\"text\" class=\"input custom-resolution\" id=\"custom-resolution\" data-custom-resolution inputmode=\"numeric\"\n        maxlength=\"13\" autocomplete=\"off\" spellcheck=\"false\" placeholder=\"1600x900\" value=\"${own ? esc(current) : ''}\"\n        aria-label=\"${tx('Custom resolution')}\" title=\"${tx('Type width x height and press Enter.')}\">` : ''}`\n    if (typing) cellClass += ' has-custom-resolution'\n  }\n\n  return `\n    <div class=\"setting-row ${modified ? 'is-modified' : ''} ${dim.disabled ? 'is-dimmed' : ''}\" data-row-key=\"${esc(def.key)}\">"])
ed(L + 'pages/settings.ts',
["function handleLaunchInput(target: HTMLInputElement | HTMLSelectElement, key: keyof LaunchOptions): void {\n  if (!target.reportValidity()) return\n", `function handleLaunchInput(target: HTMLInputElement | HTMLSelectElement, key: keyof LaunchOptions): void {
  if (!target.reportValidity()) return
  if (key === 'resolution') {
    state.customResolution = target.value === 'custom'
    if (state.customResolution) {
      refreshSettingsViewPreservingFocus()
      document.getElementById('custom-resolution')?.focus()
      return
    }
  }
`],
["function handleLaunchInput(", `/** The resolution the player typed: saved as the launch size, or the reason it cannot be. */
function handleCustomResolution(target: HTMLInputElement): void {
  const size = parseResolution(target.value)
  target.toggleAttribute('aria-invalid', !size)
  if (!size) {
    setNotice(t('Type a resolution such as 1600x900: width 640 to 7680, height 360 to 4320, no taller than wide.'), true)
    return
  }
  state.customResolution = false
  setLaunchOptionValue('resolution', size)
}

function handleLaunchInput(`],
["import { fitBadges, icons, launchFields, settingsTabs } from '../controls'", "import { fitBadges, icons, launchFields, parseResolution, settingsTabs } from '../controls'"])
let s = readFileSync(L + 'pages/settings.ts', 'utf8'); if (s.split(/\bhandleLaunchInput,/).length !== 2) throw new Error('export'); writeFileSync(L + 'pages/settings.ts', s.replace(/\bhandleLaunchInput,/, 'handleCustomResolution, handleLaunchInput,'))
s = readFileSync(L + 'main.ts', 'utf8'); if (s.split(/\bhandleLaunchInput,/).length !== 2) throw new Error('import'); writeFileSync(L + 'main.ts', s.replace(/\bhandleLaunchInput,/, 'handleCustomResolution, handleLaunchInput,'))
ed(L + 'main.ts', ["    } else if (target.dataset.option) {\n      handleLaunchInput(", "    } else if (target.dataset.customResolution != null) {\n      handleCustomResolution(target as HTMLInputElement)\n    } else if (target.dataset.option) {\n      handleLaunchInput("])
ed(L + 'pages/settings/copy.ts', ["  resolution: { label: 'Resolution', impact:", "  resolution: { label: 'Resolution', description: 'Pick Custom… to type your own size, for example 1600x900.', impact:"])
writeFileSync(L + 'projectvice.css', readFileSync(L + 'projectvice.css', 'utf8').trimEnd() + `
/* the resolution typed by the player, under its list */
.setting-control-cell.has-custom-resolution { flex-wrap: wrap; justify-content: flex-end; row-gap: 8px; }
.setting-control-cell .custom-resolution { flex: 0 0 226px; width: 226px; max-width: 100%; height: 36px; text-align: center; font-variant-numeric: tabular-nums; }
.setting-control-cell .custom-resolution[aria-invalid] { border-color: var(--danger, #e5484d); }
`)
const K = ['Custom…', 'Custom ({0})', 'Custom resolution', 'Type width x height and press Enter.', 'Type a resolution such as 1600x900: width 640 to 7680, height 360 to 4320, no taller than wide.', 'Pick Custom… to type your own size, for example 1600x900.']
const T = {
  pl: ['Własna…', 'Własna ({0})', 'Własna rozdzielczość', 'Wpisz szerokość x wysokość i naciśnij Enter.', 'Wpisz rozdzielczość, np. 1600x900: szerokość od 640 do 7680, wysokość od 360 do 4320, nie wyższa niż szeroka.', 'Wybierz „Własna…”, aby wpisać swój rozmiar, np. 1600x900.'],
  de: ['Eigene…', 'Eigene ({0})', 'Eigene Auflösung', 'Breite x Höhe eingeben und Enter drücken.', 'Auflösung wie 1600x900 eingeben: Breite 640 bis 7680, Höhe 360 bis 4320, nicht höher als breit.', '„Eigene…“ wählen, um eine eigene Größe einzugeben, z. B. 1600x900.'],
  es: ['Personalizada…', 'Personalizada ({0})', 'Resolución personalizada', 'Escribe ancho x alto y pulsa Intro.', 'Escribe una resolución como 1600x900: ancho de 640 a 7680, alto de 360 a 4320, no más alta que ancha.', 'Elige «Personalizada…» para escribir tu propio tamaño, por ejemplo 1600x900.'],
  fr: ['Personnalisée…', 'Personnalisée ({0})', 'Résolution personnalisée', 'Saisissez largeur x hauteur, puis Entrée.', 'Saisissez une résolution comme 1600x900 : largeur de 640 à 7680, hauteur de 360 à 4320, pas plus haute que large.', 'Choisissez « Personnalisée… » pour saisir votre taille, par exemple 1600x900.'],
  it: ['Personalizzata…', 'Personalizzata ({0})', 'Risoluzione personalizzata', 'Scrivi larghezza x altezza e premi Invio.', 'Scrivi una risoluzione come 1600x900: larghezza da 640 a 7680, altezza da 360 a 4320, non più alta che larga.', 'Scegli «Personalizzata…» per scrivere la tua dimensione, ad esempio 1600x900.'],
  'pt-BR': ['Personalizada…', 'Personalizada ({0})', 'Resolução personalizada', 'Digite largura x altura e pressione Enter.', 'Digite uma resolução como 1600x900: largura de 640 a 7680, altura de 360 a 4320, não mais alta que larga.', 'Escolha “Personalizada…” para digitar seu tamanho, por exemplo 1600x900.'],
  ru: ['Своё…', 'Своё ({0})', 'Своё разрешение', 'Введите ширину x высоту и нажмите Enter.', 'Введите разрешение, например 1600x900: ширина от 640 до 7680, высота от 360 до 4320, не выше ширины.', 'Выберите «Своё…», чтобы ввести размер, например 1600x900.'],
  tr: ['Özel…', 'Özel ({0})', 'Özel çözünürlük', 'Genişlik x yükseklik yazıp Enter’a basın.', '1600x900 gibi bir çözünürlük yazın: genişlik 640–7680, yükseklik 360–4320, yüksekliği genişliğini aşmamalı.', 'Kendi boyutunuzu yazmak için “Özel…” seçin, örneğin 1600x900.'],
  ar: ['مخصص…', 'مخصص ({0})', 'دقة مخصصة', 'اكتب العرض x الارتفاع ثم اضغط Enter.', 'اكتب دقة مثل 1600x900: العرض من 640 إلى 7680 والارتفاع من 360 إلى 4320، ولا يزيد الارتفاع على العرض.', 'اختر «مخصص…» لكتابة الحجم الذي تريده، مثل 1600x900.'],
  ja: ['カスタム…', 'カスタム ({0})', 'カスタム解像度', '幅x高さを入力して Enter を押します。', '1600x900 のように入力してください: 幅 640～7680、高さ 360～4320、縦長は不可。', '「カスタム…」を選ぶと 1600x900 のように自由なサイズを入力できます。'],
  ko: ['사용자 지정…', '사용자 지정 ({0})', '사용자 지정 해상도', '너비x높이를 입력하고 Enter를 누르세요.', '1600x900처럼 입력하세요: 너비 640~7680, 높이 360~4320, 높이가 너비보다 클 수 없습니다.', '‘사용자 지정…’을 선택하면 1600x900처럼 원하는 크기를 입력할 수 있습니다.'],
  'zh-CN': ['自定义…', '自定义（{0}）', '自定义分辨率', '输入 宽x高 后按 Enter。', '请输入如 1600x900 的分辨率：宽 640 至 7680，高 360 至 4320，高不能大于宽。', '选择“自定义…”可输入自己的尺寸，例如 1600x900。'],
  'zh-TW': ['自訂…', '自訂（{0}）', '自訂解析度', '輸入 寬x高 後按 Enter。', '請輸入如 1600x900 的解析度：寬 640 至 7680，高 360 至 4320，高不能大於寬。', '選擇「自訂…」可輸入自己的尺寸，例如 1600x900。'],
}
for (const f of readdirSync(L + 'locales')) { const id = f.slice(0, -3), p = L + 'locales/' + f; let c = readFileSync(p, 'utf8'); const m = c.match(/^  "Resolution": .*$/m); if (!m) { console.log('bez zmian', f); continue } if (!T[id]) throw new Error(f)
  const nl = c.includes('\r\n') ? '\r\n' : '\n'; const add = K.map((k, i) => [k, T[id][i]]).filter(([k]) => !c.includes(`\n  ${JSON.stringify(k)}:`)).map(([k, v]) => `  ${JSON.stringify(k)}: ${JSON.stringify(v)},`).join(nl)
  c = c.replace(m[0], () => add + nl + m[0]); writeFileSync(p, c) }
