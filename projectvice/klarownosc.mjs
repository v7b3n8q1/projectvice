// Local contrast ("clarity") in the layer's RCAS pass on RDNA 2 (LARP_CLARITY). Run once from the source root.
import { readFileSync, writeFileSync } from 'node:fs'
const ed = (f, ...rs) => { let s = readFileSync(f, 'utf8'); const nl = s.includes('\r\n'); s = s.replaceAll('\r\n', '\n'); for (const [a, b] of rs) { const n = s.split(a).length - 1; if (n !== 1) throw new Error(`${f}: ${n}x ${a.slice(0, 80)}`); s = s.replace(a, () => b) } writeFileSync(f, nl ? s.replaceAll('\n', '\r\n') : s) }
const G = 'crates/larp-gpu/src/'
ed(G + 'sharpen.rs',
[`    float g_strength;
    uint g_pad;`, `    float g_strength;
    float g_clarity;`],
[`    float3 outRGB = (lobe * (b + d + f + h) + e) * rcp(4.0 * lobe + 1.0);
#endif`, `    float3 outRGB = (lobe * (b + d + f + h) + e) * rcp(4.0 * lobe + 1.0);

    // ProjectVice: local contrast. The pixel's luma against a ring three pixels out, in the work
    // space: skin, cloth and wood keep the texture an upscaler smooths. It fades out as the
    // difference grows, so an edge gets no halo, and the change is bounded.
    if (g_clarity > 0.0) {
        static const int2 RING[8] = {
            int2(3, 0), int2(-3, 0), int2(0, 3), int2(0, -3), int2(2, 2), int2(-2, 2), int2(2, -2), int2(-2, -2)
        };
        float ring = 0.0;
        [unroll] for (int n = 0; n < 8; ++n) {
            ring += fast_luma(to_work(load_clamped(pos + RING[n]).rgb));
        }
        float diff = eL - ring * 0.125;
        float fade = saturate(1.0 - abs(diff) * 8.0);
        float gain = g_clarity * fade * fade * diff * rcp(max(eL, 0.02));
        outRGB *= 1.0 + clamp(gain, -0.12, 0.12);
    }
#endif`],
[`    let params = Params { width, height, strength, _pad: 0 };`, `    let params = Params { width, height, strength, clarity: clarity() };`],
[`/// For the settings menu: which sharpener runs, or why none.`, `/// How much local contrast the RCAS pass adds (0 to 2; 0: none): \`LARP_CLARITY\`, else
/// [\`RDNA2_CLARITY\`] on an RX 6000 card, whose picture is upscaled from a small render size,
/// and none elsewhere.
fn clarity() -> f32 {
    static ASKED: OnceLock<Option<f32>> = OnceLock::new();
    let asked = *ASKED.get_or_init(|| parse_clarity(std::env::var("LARP_CLARITY").ok().as_deref()));
    asked.unwrap_or(if larp_shader::emit::host_is_rdna2() { RDNA2_CLARITY } else { 0.0 })
}

const RDNA2_CLARITY: f32 = 0.5;

fn parse_clarity(text: Option<&str>) -> Option<f32> {
    let v = text?.trim().parse::<f32>().ok()?;
    v.is_finite().then_some(v.clamp(0.0, 2.0))
}

/// For the settings menu: which sharpener runs, or why none.`],
[`    #[test]
    fn mode_and_strength_round_trip_and_clamp() {`, `    #[test]
    fn the_clarity_switch_takes_a_number_within_its_range() {
        assert_eq!(parse_clarity(None), None);
        assert_eq!(parse_clarity(Some("x")), None);
        assert_eq!(parse_clarity(Some("nan")), None);
        assert_eq!(parse_clarity(Some(" 0 ")), Some(0.0));
        assert_eq!(parse_clarity(Some("9")), Some(2.0));
        assert_eq!(parse_clarity(Some("-1")), Some(0.0));
    }

    #[test]
    fn mode_and_strength_round_trip_and_clamp() {`])
let s = readFileSync(G + 'sharpen.rs', 'utf8'); if (s.split('_pad: u32').length !== 2) throw new Error('pad'); writeFileSync(G + 'sharpen.rs', s.replace('_pad: u32', 'clarity: f32'))
ed(G + 'pipeline/manifest.rs', [`    "LARP_RT_COMPACT_SEGREGATE",
    "LARP_RT_SLAB_MB",`, `    "LARP_RT_COMPACT_SEGREGATE",
    // (Nor do the texture heaps' size and the layer's own sharpening pass.)
    "LARP_TEX_BLOCK_MB",
    "LARP_CLARITY",
    "LARP_RT_SLAB_MB",`])
