import { readFileSync, writeFileSync } from 'node:fs'
const ed = (f, ...rs) => { let s = readFileSync(f, 'utf8'); const nl = s.includes('\r\n'); s = s.replaceAll('\r\n', '\n'); for (const [a, b] of rs) { const n = s.split(a).length - 1; if (n !== 1) throw new Error(`${f}: ${n}x ${a.slice(0, 80)}`); s = s.replace(a, () => b) } writeFileSync(f, nl ? s.replaceAll('\n', '\r\n') : s) }
const G = 'crates/larp-gpu/src/'
ed(G + 'discardzero.rs',
[`//! That the console zeroes was read in PengVIn (GPL-3.0, \`dev.discard_zero\`); the code is ours.`,
`//! Most of them the title writes whole before it reads them, and zeroing those is work for
//! nothing: \`discard_classes.txt\` lists the kinds of texture found so, by format, size against the
//! render and output sizes, and use. A kind it does not list, and every kind before those sizes
//! are known, is zeroed.
//!
//! That the console zeroes was read in PengVIn (GPL-3.0, \`dev.discard_zero\`), and the list is
//! its own (\`crates/pengvin-vk/src/d3d12x/discard_classes.txt\`, 0.3.2); the code is ours.`],
[`//! \`LARP_DISCARD_ZERO\`: unset, on where an AMD card has the pool in tiles; \`1\` always, \`0\` never.`,
`//! \`LARP_DISCARD_ZERO\`: unset, on where an AMD card has the pool in tiles; \`1\` always, \`0\` never;
//! \`all\`, always and without the list.`],
[`        Some("1") => Some(true),`, `        Some("1" | "all") => Some(true),`],
[`/// How a texture with \`flags\` is cleared on a list`, `/// A kind of texture as the list names them: format, width, height, depth, mips, layers, and the
/// layout the barrier leads to.
type Kind = [u32; 7];

/// The kinds that need no zeroes at a render and an output size.
#[derive(Default)]
struct Kinds {
    sizes: [[u32; 2]; 2],
    skip: std::collections::HashSet<Kind>,
}

static KINDS: std::sync::RwLock<Option<Kinds>> = std::sync::RwLock::new(None);

/// The title's render and output sizes, at each dispatch of its upscaler.
pub(crate) fn sizes(render: [u32; 2], output: [u32; 2]) {
    if !on() || render.contains(&0) || output.contains(&0) {
        return;
    }
    if KINDS.read().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|k| k.sizes == [render, output]) {
        return;
    }
    let skip = if std::env::var("LARP_DISCARD_ZERO").is_ok_and(|v| v.trim() == "all") {
        Default::default()
    } else {
        kinds_at(include_str!("discard_classes.txt"), render, output)
    };
    tracing::info!(?render, ?output, kinds_left = skip.len(), "discarded textures: zeroed, but for the kinds the title writes whole");
    *KINDS.write().unwrap_or_else(|e| e.into_inner()) = Some(Kinds { sizes: [render, output], skip });
}

/// A side of the list ("1024", "r", "o/4", "ceil(r/8)", "floor(o/128)") at a render and an output
/// side: the values it may have.
fn side(text: &str, render: u32, output: u32) -> Option<[u32; 2]> {
    if let Ok(n) = text.parse() {
        return Some([n; 2]);
    }
    let (inner, only) = match text.strip_suffix(')') {
        Some(t) => match t.strip_prefix("ceil(") {
            Some(t) => (t, 1),
            None => (t.strip_prefix("floor(")?, 0),
        },
        None => (text, 2),
    };
    let (of, by) = inner.split_once('/').unwrap_or((inner, "1"));
    let (of, by) = (match of { "r" => render, "o" => output, _ => return None }, by.parse::<u32>().ok().filter(|&b| b != 0)?);
    let (low, high) = (of / by, of.div_ceil(by));
    Some(match only { 0 => [low; 2], 1 => [high; 2], _ => [low, high] })
}

/// The list's kinds marked 0 at these sizes, less those a row marked otherwise names too.
fn kinds_at(list: &str, render: [u32; 2], output: [u32; 2]) -> std::collections::HashSet<Kind> {
    let (mut skip, mut need) = (std::collections::HashSet::new(), std::collections::HashSet::new());
    for row in list.lines().filter(|l| !l.starts_with('#')) {
        let c: Vec<&str> = row.split('\\t').collect();
        let kinds = (|| {
            let n = |i: usize| c.get(i)?.parse::<u32>().ok();
            let layout = u32::from_str_radix(c.get(8)?.strip_prefix("0x")?, 16).ok()?;
            let (w, h) = (side(c.get(3)?, render[0], output[0])?, side(c.get(4)?, render[1], output[1])?);
            let (format, depth, mips, layers) = (n(2)?, n(5)?, n(6)?, n(7)?);
            Some([(0, 0), (0, 1), (1, 0), (1, 1)].map(|(i, j)| [format, w[i], h[j], depth, mips, layers, layout]))
        })();
        if let Some(kinds) = kinds {
            if c[1] == "0" { skip.extend(kinds) } else { need.extend(kinds) }
        }
    }
    skip.retain(|k| !need.contains(k));
    skip
}

fn kind_of(desc: &D3D12_RESOURCE_DESC, layout: u32) -> Kind {
    let volume = desc.Dimension == D3D12_RESOURCE_DIMENSION_TEXTURE3D;
    let (depth, layers) = if volume { (desc.DepthOrArraySize, 1) } else { (1, desc.DepthOrArraySize) };
    // (The host reads in GENERIC_READ what the title leads to SHADER_RESOURCE.)
    let layout = if layout == 1 { 6 } else { layout };
    [desc.Format.0 as u32, desc.Width as u32, desc.Height, u32::from(depth), u32::from(desc.MipLevels), u32::from(layers), layout]
}

/// How a texture with \`flags\` is cleared on a list`],
[`static COUNT: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];`, `static COUNT: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];`],
[`/// Counts since the last report: targets, unordered, left.`, `/// Counts since the last report: targets, unordered, left, of a kind that needs none.`],
[`    for (t, &(copy, _)) in textures.iter_mut().zip(says) {`, `    let kinds = KINDS.read().unwrap_or_else(|e| e.into_inner());
    for (t, &(copy, _)) in textures.iter_mut().zip(says) {`],
[`        COUNT[how as usize].fetch_add(1, Relaxed);`, `        // SAFETY: a live texture.
        if kinds.as_ref().is_some_and(|k| k.skip.contains(&kind_of(unsafe { &copies[copy].texture.GetDesc() }, t.layout[1]))) {
            COUNT[3].fetch_add(1, Relaxed);
            continue;
        }
        COUNT[how as usize].fetch_add(1, Relaxed);`],
[`    let c: [f64; 3] = std::array::from_fn`, `    let c: [f64; 4] = std::array::from_fn`],
[`{:.1} by unordered access, {:.1} left (depth, or neither use)",
        c[0],
        c[1],
        c[2]`, `{:.1} by unordered access, {:.1} left (depth, or neither use), {:.1} of kinds that need none",
        c[0],
        c[1],
        c[2],
        c[3]`],
[`    #[test]
    fn typeless_formats`, `    #[test]
    fn the_list_is_read_against_the_sizes() {
        assert_eq!(side("1024", 1, 1), Some([1024; 2]));
        assert_eq!(side("r", 1280, 1920), Some([1280; 2]));
        assert_eq!(side("o/8", 720, 1084), Some([135, 136]));
        assert_eq!(side("ceil(r/64)", 720, 1080), Some([12; 2]));
        assert_eq!(side("floor(r/64)", 720, 1080), Some([11; 2]));
        assert_eq!(side("x/2", 1, 1), None);
        // A row marked 1 wins over a row marked 0 of the same kind, and so does "?".
        let rows = "# c\\n1\\t0\\t10\\tr\\tr\\t1\\t1\\t1\\t0x3\\n2\\t1\\t10\\t1280\\t720\\t1\\t1\\t1\\t0x3\\n3\\t0\\t26\\to/4\\to/4\\t1\\t1\\t1\\t0x2";
        let skip = kinds_at(rows, [1280, 720], [1920, 1080]);
        assert_eq!(skip.into_iter().collect::<Vec<_>>(), [[26, 480, 270, 1, 1, 1, 2]]);
        let all = kinds_at(include_str!("discard_classes.txt"), [1280, 720], [1920, 1080]);
        assert!(all.len() > 200, "{}", all.len());
    }

    #[test]
    fn typeless_formats`])
let d = readFileSync(G + 'dlss.rs', 'utf8'); const m = d.match(/    let upscale: \[u32; 2\] = [^\n]*\n/); if (!m) throw new Error('upscale'); if (d.split(m[0]).length !== 2) throw new Error('upscale x')
writeFileSync(G + 'dlss.rs', d.replace(m[0], () => m[0] + '    crate::discardzero::sizes(render, upscale);\n'))
