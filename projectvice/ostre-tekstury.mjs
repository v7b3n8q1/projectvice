// Blurrier textures when VRAM fills (LARP_TEXTURE_THINNING, launcher: Advanced, Memory): auto as before, sharp only past the card's budget and never the nearest, off never. Run once from the source root.
import { readFileSync, writeFileSync, readdirSync } from 'node:fs'
const ed = (f, ...rs) => { let s = readFileSync(f, 'utf8'); const nl = s.includes('\r\n'); s = s.replaceAll('\r\n', '\n'); for (const [a, b] of rs) { const n = s.split(a).length - 1; if (n !== 1) throw new Error(`${f}: ${n}x ${a.slice(0, 90)}`); s = s.replace(a, () => b) } writeFileSync(f, nl ? s.replaceAll('\n', '\r\n') : s) }
const L = 'launcher/src/', T = 'launcher/src-tauri/src/'
ed('crates/larp-gpu/src/cardmem.rs',
["/// The streaming pressure: how far the streamed textures are thinned below\n", `/// How far the streaming pressure may thin textures (\`LARP_TEXTURE_THINNING\`), the player's choice between
/// detail and memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Thinning {
    /// Near the card's target already, and up to every texture past its budget.
    Auto,
    /// Only once the card is past its budget or the title's pool refuses, and never the nearest textures.
    Sharp,
    /// Never. Past its budget the card pages to system memory, which stutters.
    Off,
}

impl Thinning {
    fn parse(text: &str) -> Option<Thinning> {
        match text.trim().to_ascii_lowercase().as_str() {
            "" | "auto" | "1" | "on" => Some(Thinning::Auto),
            "sharp" => Some(Thinning::Sharp),
            "off" | "0" => Some(Thinning::Off),
            _ => None,
        }
    }

    /// The most [\`Pressure::level\`] it lets the pressure reach ([\`adaptive_drop\`]: the nearest band is whole
    /// up to 2).
    fn most(self) -> u32 {
        match self {
            Thinning::Auto => MOST_PRESSURE,
            Thinning::Sharp => CARD_OVER_MOST,
            Thinning::Off => 0,
        }
    }
}

fn thinning() -> Thinning {
    static MODE: std::sync::OnceLock<Thinning> = std::sync::OnceLock::new();
    *MODE.get_or_init(|| {
        let text = std::env::var("LARP_TEXTURE_THINNING").unwrap_or_default();
        let mode = Thinning::parse(&text).unwrap_or_else(|| {
            tracing::warn!(text, "LARP_TEXTURE_THINNING: expects auto, sharp or off; auto is used");
            Thinning::Auto
        });
        tracing::info!(?mode, "streaming pressure: textures thinned when the card's memory fills (LARP_TEXTURE_THINNING)");
        mode
    })
}

/// The streaming pressure: how far the streamed textures are thinned below
`],
["    /// Steps by one frame's figures; the new level if it changed.\n    pub(crate) fn step(&mut self, s: Sample) -> Option<u32> {\n", `    /// Steps by one frame's figures as \`mode\` lets it; the new level if it changed.
    fn step_as(&mut self, mut s: Sample, mode: Thinning) -> Option<u32> {
        if mode == Thinning::Sharp {
            // Near the target is not full yet.
            s.card_over = s.card_over_budget;
        }
        let pressed = s.refused > 0 || s.card_over || s.card_over_budget;
        if pressed && self.level >= mode.most() {
            self.hot = 0;
            self.calm = 0;
            return None;
        }
        self.step(s)
    }

    /// Steps by one frame's figures; the new level if it changed.
    pub(crate) fn step(&mut self, s: Sample) -> Option<u32> {
`],
["    if let Some(level) = p.step(Sample { refused, pool_milli, card_over, card_over_budget }) {\n", "    let sample = Sample { refused, pool_milli, card_over, card_over_budget };\n    let mode = thinning();\n    let stepped = if mode == Thinning::Auto { p.step(sample) } else { p.step_as(sample, mode) };\n    if let Some(level) = stepped {\n"],
["    #[test]\n    fn a_card_with_room_is_never_thinned() {\n", `    #[test]
    fn thinning_off_never_starts_and_sharp_spares_the_nearest_and_waits_for_the_budget() {
        const OVER_TARGET: Sample = Sample { refused: 0, pool_milli: 500, card_over: true, card_over_budget: false };
        const OVER_BUDGET: Sample = Sample { refused: 0, pool_milli: 500, card_over: true, card_over_budget: true };
        let run = |p: &mut Pressure, s: Sample, mode, frames: u32| (0..frames).filter_map(|_| p.step_as(s, mode)).collect::<Vec<_>>();
        for s in [OVER_TARGET, OVER_BUDGET, PRESSED, CALM] {
            let mut p = Pressure::default();
            // A paging stall asks for a level at once: not here.
            p.paging_stalled();
            assert!(run(&mut p, s, Thinning::Off, 10_000).is_empty());
            assert_eq!(p.level, 0);
        }
        let mut p = Pressure::default();
        assert!(run(&mut p, OVER_TARGET, Thinning::Sharp, 10_000).is_empty(), "nearly full is not full");
        assert_eq!(run(&mut p, OVER_BUDGET, Thinning::Sharp, 10_000), [1, 2]);
        assert_eq!(adaptive_drop(p.level, 3), 0, "the nearest stay whole");
        // Back under the budget the detail comes back.
        assert_eq!(run(&mut p, OVER_TARGET, Thinning::Sharp, LOWER_FRAMES * 20), [1, 0]);
        let mut p = Pressure::default();
        assert_eq!(run(&mut p, PRESSED, Thinning::Sharp, 10_000), [1, 2]);
        for (text, mode) in [("", Some(Thinning::Auto)), ("auto", Some(Thinning::Auto)), (" Sharp ", Some(Thinning::Sharp)), ("OFF", Some(Thinning::Off)), ("0", Some(Thinning::Off)), ("maybe", None)] {
            assert_eq!(Thinning::parse(text), mode, "{text}");
        }
    }

    #[test]
    fn a_card_with_room_is_never_thinned() {
`])
ed(T + 'config.rs', ["    pub kept_mips_mb: Option<u64>,\n", "    pub kept_mips_mb: Option<u64>,\n    /// Blurrier textures when VRAM fills: auto, sharp (past the budget, never the nearest) or off.\n    pub texture_thinning: String,\n"], ["            kept_mips_mb: None,\n", "            kept_mips_mb: None,\n            texture_thinning: \"auto\".into(),\n"],
["            matches!(options.rt.as_str(), \"hardware\" | \"off\"),\n            \"Choose a ray tracing mode\"\n        );\n", "            matches!(options.rt.as_str(), \"hardware\" | \"off\"),\n            \"Choose a ray tracing mode\"\n        );\n        ensure!(\n            matches!(options.texture_thinning.as_str(), \"auto\" | \"sharp\" | \"off\"),\n            \"Choose when textures may blur\"\n        );\n"])
ed(T + 'process/environment.rs', ["    if let Some(mb) = launch.kept_mips_mb {\n", "    if launch.texture_thinning != \"auto\" {\n        child.env(\"LARP_TEXTURE_THINNING\", &launch.texture_thinning);\n    }\n    if let Some(mb) = launch.kept_mips_mb {\n"], ['    "LARP_KEPT_MIPS_MB",\n', '    "LARP_KEPT_MIPS_MB",\n    "LARP_TEXTURE_THINNING",\n'])
ed(T + 'diagnostics.rs', ['            "keptMipsMb": opt.kept_mips_mb,', '            "textureThinning": opt.texture_thinning,\n            "keptMipsMb": opt.kept_mips_mb,'])
ed(T + 'tests_contract.rs', ['"keptMipsMb": null,\n', '"keptMipsMb": null, "textureThinning": "auto",\n'])
ed(T + 'process/tests_launch.rs', ["#[test]\nfn stretch_reaches_the_game_only_when_it_is_on() {", `#[test]
fn texture_thinning_reaches_the_game_only_when_changed_and_a_wrong_one_is_refused() {
    let temp = tempfile::tempdir().unwrap();
    let mut cfg = shader_config(temp.path());
    for (mode, expected) in [("auto", None), ("sharp", Some("sharp")), ("off", Some("off"))] {
        cfg.launch.texture_thinning = mode.into();
        assert!(cfg.validate().is_ok(), "{mode}");
        let cmd = build(&LaunchContext, &cfg, temp.path(), Kind::Play, None, true, Some((1920, 1080))).unwrap();
        assert_eq!(child_env(&cmd, "LARP_TEXTURE_THINNING"), expected.map(std::ffi::OsStr::new));
    }
    cfg.launch.texture_thinning = "never".into();
    assert!(cfg.validate().is_err());
}

#[test]
fn stretch_reaches_the_game_only_when_it_is_on() {`])
ed(L + 'types.ts', ["  keptMipsMb: number | null\n", "  keptMipsMb: number | null\n  textureThinning: 'auto' | 'sharp' | 'off'\n"])
ed(L + 'controls.ts', ["  {\n    key: 'mipBias',", "  {\n    key: 'textureThinning',\n    label: 'Blurry textures when VRAM fills',\n    description: '',\n    control: 'select',\n    choices: [['auto', 'Auto'], ['sharp', 'Last resort'], ['off', 'Off']],\n  },\n  {\n    key: 'mipBias',"], ["  'subrenderWorkers',\n  'mipBias',", "  'subrenderWorkers',\n  'textureThinning',\n  'mipBias',"])
ed(L + 'pages/settings/sections.ts', ["['Memory', ['cardBudget',", "['Memory', ['textureThinning', 'cardBudget',"])
ed(L + 'pages/settings/copy.ts', ["  cardBudget: { label: 'VRAM limit',", "  textureThinning: {\n    label: 'Blurry textures when VRAM fills',\n    description: 'Auto blurs distant textures early to keep the game smooth. Last resort waits until VRAM is really full and never blurs the nearest. Off never blurs, but the game can stutter badly when VRAM runs out.',\n    impact: { VRAM: 2 },\n  },\n  cardBudget: { label: 'VRAM limit',"])
const K = ['Blurry textures when VRAM fills', 'Last resort', 'Auto blurs distant textures early to keep the game smooth. Last resort waits until VRAM is really full and never blurs the nearest. Off never blurs, but the game can stutter badly when VRAM runs out.']
const N = {
  pl: ['Rozmyte tekstury przy pełnym VRAM', 'W ostateczności', 'Auto wcześnie rozmywa dalekie tekstury, żeby gra była płynna. „W ostateczności” czeka, aż VRAM naprawdę się zapełni, i nigdy nie rozmywa najbliższych. „Wył.” nigdy nie rozmywa, ale gdy zabraknie VRAM, gra może mocno przycinać.'],
  de: ['Unscharfe Texturen bei vollem VRAM', 'Nur im Notfall', 'Auto macht entfernte Texturen früh unscharf, damit das Spiel flüssig bleibt. „Nur im Notfall“ wartet, bis der VRAM wirklich voll ist, und verschont die nächsten. „Aus“ macht nie unscharf, kann bei vollem VRAM aber stark ruckeln.'],
  es: ['Texturas borrosas al llenarse la VRAM', 'Último recurso', 'Auto difumina pronto las texturas lejanas para mantener la fluidez. Último recurso espera a que la VRAM esté realmente llena y nunca difumina las más cercanas. Desactivado nunca difumina, pero puede haber tirones fuertes si se acaba la VRAM.'],
  fr: ['Textures floues quand la VRAM est pleine', 'En dernier recours', 'Auto floute tôt les textures éloignées pour garder le jeu fluide. En dernier recours attend que la VRAM soit vraiment pleine et ne floute jamais les plus proches. Désactivé ne floute jamais, mais le jeu peut fortement saccader si la VRAM manque.'],
  it: ['Texture sfocate con VRAM piena', 'Ultima risorsa', 'Auto sfoca presto le texture lontane per mantenere il gioco fluido. Ultima risorsa attende che la VRAM sia davvero piena e non sfoca mai le più vicine. Disattivato non sfoca mai, ma il gioco può scattare molto se la VRAM finisce.'],
  'pt-BR': ['Texturas borradas com VRAM cheia', 'Último recurso', 'Auto desfoca cedo as texturas distantes para manter o jogo fluido. Último recurso espera a VRAM encher de verdade e nunca desfoca as mais próximas. Desligado nunca desfoca, mas o jogo pode travar bastante se a VRAM acabar.'],
  ru: ['Размытые текстуры при полной видеопамяти', 'В крайнем случае', 'Авто заранее размывает дальние текстуры ради плавности. «В крайнем случае» ждёт, пока видеопамять действительно заполнится, и не трогает ближайшие. «Выкл.» не размывает никогда, но при нехватке видеопамяти возможны сильные рывки.'],
  tr: ['VRAM dolunca bulanık dokular', 'Son çare', 'Otomatik, oyunu akıcı tutmak için uzak dokuları erkenden bulanıklaştırır. Son çare, VRAM gerçekten dolana kadar bekler ve en yakınları asla bulanıklaştırmaz. Kapalı hiç bulanıklaştırmaz ama VRAM bitince oyun çok takılabilir.'],
  ar: ['خامات ضبابية عند امتلاء VRAM', 'كحل أخير', 'تلقائي يطمس الخامات البعيدة مبكرًا للحفاظ على سلاسة اللعبة. «كحل أخير» ينتظر حتى تمتلئ VRAM فعلًا ولا يطمس الأقرب أبدًا. الإيقاف لا يطمس أبدًا، لكن اللعبة قد تتقطع بشدة عند نفاد VRAM.'],
  ja: ['VRAM 不足時のテクスチャぼかし', '最終手段', '自動は滑らかさを保つため遠くのテクスチャを早めにぼかします。最終手段は VRAM が本当に満杯になるまで待ち、最も近いものはぼかしません。オフは一切ぼかしませんが、VRAM が尽きると激しくカクつくことがあります。'],
  ko: ['VRAM이 가득 찰 때 텍스처 흐림', '최후의 수단', '자동은 부드러움을 위해 먼 텍스처를 일찍 흐리게 합니다. 최후의 수단은 VRAM이 정말 가득 찰 때까지 기다리며 가장 가까운 것은 흐리지 않습니다. 끔은 절대 흐리지 않지만 VRAM이 부족하면 심하게 끊길 수 있습니다.'],
  'zh-CN': ['显存占满时模糊纹理', '万不得已时', '自动会提前模糊远处纹理以保持流畅。“万不得已时”会等到显存真正占满，且绝不模糊最近的纹理。关闭则从不模糊，但显存耗尽时游戏可能严重卡顿。'],
  'zh-TW': ['顯示記憶體用滿時模糊紋理', '萬不得已時', '自動會提前模糊遠處紋理以保持流暢。「萬不得已時」會等到顯示記憶體真正用滿，且絕不模糊最近的紋理。關閉則從不模糊，但顯示記憶體耗盡時遊戲可能嚴重卡頓。'],
}
for (const f of readdirSync(L + 'locales')) { const id = f.slice(0, -3), p = L + 'locales/' + f; const c = readFileSync(p, 'utf8'); const m = c.match(/^  "Resolution": .*$/m); if (!m) continue; if (!N[id]) throw new Error(f)
  const nl = c.includes('\r\n') ? '\r\n' : '\n'; writeFileSync(p, c.replace(m[0], () => K.map((k, i) => [k, N[id][i]]).filter(([k]) => !c.includes(`\n  ${JSON.stringify(k)}:`)).map(([k, v]) => `  ${JSON.stringify(k)}: ${JSON.stringify(v)},`).join(nl) + nl + m[0])) }
