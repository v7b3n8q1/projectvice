// F10 on small cards: an option that makes the title build its render targets again waits for the next start. Seen on an RX 6600 (8 GB):
// after "motion blur" was switched in game the old alias pool stayed beside the new one (1433 -> 2859 MB) and 17 fps became 6. Run once.
import { readFileSync, writeFileSync } from 'node:fs'
const C = process.argv[2] + '/crates/'
const once = (f, pairs) => { let t = readFileSync(C + f, 'utf8').replaceAll('\r\n', '\n'); for (const [a, b] of pairs) { const n = t.split(a).length - 1; if (n !== 1) throw new Error(`${f}: ${n} places for: ${a.slice(0, 90)}`); t = t.replace(a, () => b) } writeFileSync(C + f, t) }
once('larp-gpu/src/cardmem.rs', [['/// Whether the small host copies are packed into heaps they share\n', `/// A card whose budget is under 10 GiB, by the first figures there are and then for the run (none yet: no).
pub fn small_card() -> bool {
    static SMALL: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    SMALL.get().copied().unwrap_or_else(|| figures().is_some_and(|f| *SMALL.get_or_init(|| f.budget < 10 << 30)))
}

/// Whether the small host copies are packed into heaps they share
`]])
once('larp-hle/src/settings.rs', [
  ['                upscaler_when(larp_gpu::dlss::live(), defer)\n            }\n            w => w,', '                upscaler_when(larp_gpu::dlss::live(), defer || resets_wait())\n            }\n            When::Reset => reset_when(resets_wait()),\n            w => w,'],
  ['/// The menu writes the new value to disk in all three cases.', `/// Whether an option that has the title build its render targets again waits for the next start. On a small card the
/// old targets' memory was seen to stay beside the new (an RX 6600: 1.4 GB more, 17 fps to 6 until the game was
/// closed). \`LARP_LIVE_RESETS=1\` changes them at once all the same.
fn resets_wait() -> bool {
    static LIVE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    larp_gpu::cardmem::small_card() && !*LIVE.get_or_init(|| larp_core::switch::on("LARP_LIVE_RESETS"))
}

fn reset_when(wait: bool) -> When {
    if wait { When::Start("a card with little memory: the title's old render targets would stay beside the new") } else { When::Reset }
}

/// The menu writes the new value to disk in all three cases.`],
  ['        assert!(matches!(upscaler_when(false, true), When::Start(_)));\n', `        assert!(matches!(upscaler_when(false, true), When::Start(_)));
        assert_eq!(reset_when(false), When::Reset);
        assert!(matches!(reset_when(true), When::Start(_)));
        // Only options that build the targets again wait; the player's live ones stay live.
        for key in ["texture_detail", "crowd_density", "frame_generation", "upscaler_sharpening"] {
            let def = SETTINGS.iter().find(|s| s.key == key).unwrap();
            assert_eq!(def.when, When::Now, "{key}");
        }
        assert_eq!(SETTINGS.iter().find(|s| s.key == "motion_blur").unwrap().when, When::Reset);
`],
])
console.log('resets wait on small cards')
