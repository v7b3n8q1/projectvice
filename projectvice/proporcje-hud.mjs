// With the picture stretched over the monitor (LARP_BORDERLESS_STRETCH), the title's HUD is laid out in the monitor's shape and the layer's panels are squeezed by as much as the window stretches them, so both look as at the monitor's own shape. Run once from the source root.
import { readFileSync, writeFileSync } from 'node:fs'
const ed = (f, ...rs) => { let s = readFileSync(f, 'utf8'); const nl = s.includes('\r\n'); s = s.replaceAll('\r\n', '\n'); for (const [a, b, times = 1] of rs) { const n = s.split(a).length - 1; if (n !== times) throw new Error(`${f}: ${n}x ${a.slice(0, 90)}`); s = s.replaceAll(a, () => b) } writeFileSync(f, nl ? s.replaceAll('\n', '\r\n') : s) }
const U = 'crates/larp-ultrawide/src/', O = 'crates/larp-gpu/src/overlay/'
ed(U + 'options.rs',
["    pub hosted: bool,\n}", "    pub hosted: bool,\n    /// VODKA: the monitor's size when the picture is stretched over it whole (`LARP_BORDERLESS_STRETCH`): the UI is\n    /// then laid out in its shape, so the stretch gives the HUD its own proportions back.\n    pub screen: Option<(u32, u32)>,\n}"],
["    hosted_with(ini, res, larp_own_resolution())\n}", "    let mut o = hosted_with(ini, res, larp_own_resolution());\n    o.screen = stretched_over();\n    o\n}\n\n/// The primary monitor when VODKA stretches its borderless window over it.\nfn stretched_over() -> Option<(u32, u32)> {\n    let on = |name: &str, texts: &[&str]| std::env::var(name).is_ok_and(|v| texts.contains(&v.trim().to_ascii_lowercase().as_str()));\n    if !on(\"LARP_BORDERLESS_STRETCH\", &[\"1\", \"on\", \"true\"]) || on(\"LARP_DISPLAY_MODE\", &[\"windowed\", \"window\", \"0\"]) {\n        return None;\n    }\n    screen_size()\n}"],
["borderless, loading_fill, hosted: false }", "borderless, loading_fill, hosted: false, screen: None }"])
ed(U + 'patches.rs',
["    let ui = hud_k(o).map_or(0, |k| (rx as f64 * k * ry as f64 * k) as u64);", "    let ui = hud_ui(o).map_or(0, |(w, h)| w as u64 * h as u64);"],
["    let menu_k = hud_k(o).filter(|k| *k > 1.001);", "    // Not over a stretched picture: one factor cannot give both sides, and the UI is 4K's own there.\n    let menu_k = hud_k(o).filter(|k| *k > 1.001 && stretched_ui(o).is_none());"],
["    if let (Some(k), Some(at)) = (hud_k(o), hud_at) {\n        let (code, mut sites) = hud_stubs(rx, ry, k, at);", "    if let (Some(ui), Some(at)) = (hud_ui(o), hud_at) {\n        let (code, mut sites) = hud_stubs(rx, ry, ui, at);"],
["/// Tiny assembler: bytes at RVA `at`", `/// The UI size over a picture the window stretches to a monitor of another shape ([\`Options::screen\`]): the
/// monitor's shape at 4K proportions, drawn over the whole output, which the window then stretches back to it.
fn stretched_ui(o: &Options) -> Option<(u32, u32)> {
    let ((rx, ry), (sw, sh)) = (o.res?, o.screen?);
    if rx == 0 || ry == 0 || sw == 0 || sh == 0 {
        return None;
    }
    let shape = (sw as f64 / sh as f64) / (rx as f64 / ry as f64);
    if (shape - 1.0).abs() <= 0.01 {
        return None;
    }
    let k = (ui_scale(sw, sh) / o.hud_scale.unwrap_or(1.0)).min(16384.0 / sw.max(sh) as f64);
    let even = |v: u32| (v as f64 * k / 2.0).round() as u32 * 2;
    Some((even(sw), even(sh)))
}

/// The size the UI is laid out at where it is not the output's.
fn hud_ui(o: &Options) -> Option<(u32, u32)> {
    stretched_ui(o).or_else(|| {
        let (w, h) = o.res?;
        hud_k(o).map(|k| ((w as f64 * k).round() as u32, (h as f64 * k).round() as u32))
    })
}

/// Tiny assembler: bytes at RVA \`at\``],
["fn hud_stubs(w: u32, h: u32, k: f64, at: usize) -> (Vec<u8>, Vec<Patch>) {", "fn hud_stubs(w: u32, h: u32, (sw, sh): (u32, u32), at: usize) -> (Vec<u8>, Vec<Patch>) {"],
["    let r = |v: f64| v.round() as u32;\n    let mut a = Asm { at, c: vec![0; 0x20], labels: vec![], fix: vec![] };\n    a.d(r(w as f64 * k)).d(r(h as f64 * k)).c.resize(0x80, 0);", "    let mut a = Asm { at, c: vec![0; 0x20], labels: vec![], fix: vec![] };\n    a.d(sw).d(sh).c.resize(0x80, 0);"],
["    let (sw, sh) = (r(w as f64 * k), r(h as f64 * k));\n", ""],
["    pause_map(&mut a, &mut p, (w, h), (r(w as f64 * k), r(h as f64 * k)));", "    pause_map(&mut a, &mut p, (w, h), (sw, sh));"],
["    Some(hud_k(o).map_or(res, |k| ((res.0 as f64 * k).round() as u32, (res.1 as f64 * k).round() as u32)))", "    Some(hud_ui(o).unwrap_or(res))"],
["if !hud_tried && hud_k(&o).is_some() &&", "if !hud_tried && hud_ui(&o).is_some() &&"],
["        let (c, p) = super::hud_stubs(3440, 1440, 1.5, at);", "        let (c, p) = super::hud_stubs(3440, 1440, (5160, 2160), at);"],
["    #[test]\n    fn full_render_scale_only_on_the_title_bytes() {", `    #[test]
    fn a_stretched_picture_gets_its_ui_in_the_monitors_shape() {
        let o = |res, screen| crate::options::Options { res: Some(res), screen, hosted: true, ..Default::default() };
        for res in [(1440, 1080), (1080, 1080), (1280, 1080), (2560, 1080)] {
            assert_eq!(super::ui_size(&o(res, Some((1920, 1080)))), Some((3840, 2160)), "{res:?}");
            assert_eq!(super::ui_size(&o(res, Some((2560, 1600)))), Some((3840, 2400)), "{res:?}");
        }
        // Not stretched, or of the monitor's shape: as without it.
        assert_eq!(super::ui_size(&o((1440, 1080), None)), Some((3840, 2880)));
        for screen in [None, Some((1920, 1080)), Some((1366, 768))] {
            assert_eq!(super::ui_size(&o((1600, 900), screen)), Some((3840, 2160)));
        }
        // The submenus' own factor is left out only then.
        let menus = |o| super::memory_only(&o, None, None).iter().any(|p| p.0 == super::MENU_CAVE);
        assert!(menus(o((1440, 1080), None)) && !menus(o((1440, 1080), Some((1920, 1080)))));
    }

    #[test]
    fn full_render_scale_only_on_the_title_bytes() {`])
ed('crates/larp-gpu/src/host.rs',
["/// Full-monitor black backdrop window behind a letterboxed borderless game window.\n", `/// Packed size of the monitor the borderless window stretches a picture of another shape over; 0: it does not.
static STRETCHED_OVER: AtomicU64 = AtomicU64::new(0);

/// The size a \`size\` picture has in the shape it is seen in: itself, or wider or taller where the window
/// stretches it over a monitor of another shape. What is laid out at this size and squeezed into the picture
/// looks as laid out.
pub(crate) fn seen_size(size: (u32, u32)) -> (u32, u32) {
    let over = STRETCHED_OVER.load(Ordering::Acquire);
    seen_over(size, ((over >> 32) as u32, over as u32))
}

fn seen_over((w, h): (u32, u32), (mw, mh): (u32, u32)) -> (u32, u32) {
    if w == 0 || h == 0 || mw == 0 || mh == 0 {
        return (w, h);
    }
    let (w64, h64, mw64, mh64) = (u64::from(w), u64::from(h), u64::from(mw), u64::from(mh));
    let wide = ((h64 * mw64 + mh64 / 2) / mh64) as u32;
    if wide >= w { (wide, h) } else { (w, ((w64 * mh64 + mw64 / 2) / mw64) as u32) }
}

/// Full-monitor black backdrop window behind a letterboxed borderless game window.
`],
["        let letterboxed = fit_w < mw || fit_h < mh;\n        let borderless_h", "        let letterboxed = fit_w < mw || fit_h < mh;\n        let stretched = !letterboxed && fit_aspect(mw, mh, sw, sh) != (0, 0, mw, mh);\n        STRETCHED_OVER.store(if stretched { (mw as u64) << 32 | mh as u64 } else { 0 }, Ordering::Release);\n        let borderless_h"],
["        if let Some(was) = was.filter(|w| w.hwnd == hwnd.0 as usize) {\n            hide_backdrop();\n", "        if let Some(was) = was.filter(|w| w.hwnd == hwnd.0 as usize) {\n            hide_backdrop();\n            STRETCHED_OVER.store(0, Ordering::Release);\n"],
["        ASKED_BORDERLESS, ASKED_WINDOWED, Borderless, PerMonitorDpiAwareness, fit_aspect,\n        startup_borderless,\n    };\n", `        ASKED_BORDERLESS, ASKED_WINDOWED, Borderless, PerMonitorDpiAwareness, fit_aspect, seen_over,
        startup_borderless,
    };

    #[test]
    fn a_stretched_picture_is_seen_in_the_monitors_shape() {
        assert_eq!(seen_over((1440, 1080), (1920, 1080)), (1920, 1080));
        assert_eq!(seen_over((1080, 1080), (1920, 1080)), (1920, 1080));
        assert_eq!(seen_over((720, 540), (1920, 1080)), (960, 540));
        assert_eq!(seen_over((2560, 1080), (1920, 1080)), (2560, 1440));
        assert_eq!(seen_over((1440, 1080), (0, 0)), (1440, 1080), "not stretched");
        assert_eq!(seen_over((0, 0), (1920, 1080)), (0, 0));
    }
`])
ed(O + 'copy.rs',
["    pub size: (u32, u32),\n    pub percent: u32,", "    pub size: (u32, u32),\n    /// What the panels are laid out for: \`size\` in the shape it is seen in ([`crate::host::seen_size`]).\n    pub seen: (u32, u32),\n    pub percent: u32,".replaceAll('\\`', '`')],
["        Self { size, percent, position, opacity: super::overlay_opacity() }", "        Self { size, seen: crate::host::seen_size(size), percent, position, opacity: super::overlay_opacity() }"],
["    upload: Upload,\n    fit: Fit,\n}", "    upload: Upload,\n    /// Where it is drawn, in the output's pixels.\n    fit: Fit,\n    /// Where it was laid out, and how large, in [`Output::seen`]'s pixels: what the notices make room for.\n    laid: (Fit, u32, u32),\n}"],
["pub(super) fn prepare(\n    host: &Host, pool: &Arc<Mutex<Pool>>, output: Output, picture: &Picture, fit: Fit,\n) -> Option<Arc<Prepared>> {\n", `/// Where \`length\` pixels from \`start\` of \`from\` are in \`to\`.
fn squeezed(start: u32, length: u32, from: u32, to: u32) -> (u32, u32) {
    if from == to || from == 0 {
        return (start, length);
    }
    let at = |v: u32| ((u64::from(v) * u64::from(to) + u64::from(from) / 2) / u64::from(from)) as u32;
    let begin = at(start);
    (begin, at(start + length).saturating_sub(begin).max(1))
}

/// For each of \`to\` pixels, the first of the \`from\` ones it covers and the share of each (sum 1).
fn shares(from: u32, to: u32) -> Vec<(usize, Vec<f32>)> {
    let step = from as f32 / to as f32;
    (0..to).map(|i| {
        let (a, b) = (i as f32 * step, ((i + 1) as f32 * step).min(from as f32));
        let first = a as u32;
        let last = (b.ceil() as u32).clamp(first + 1, from);
        let weights: Vec<f32> = (first..last)
            .map(|p| (b.min(p as f32 + 1.0) - a.max(p as f32)).max(0.0))
            .collect();
        let sum = weights.iter().sum::<f32>().max(1e-6);
        (first as usize, weights.into_iter().map(|w| w / sum).collect())
    }).collect()
}

/// The picture at another size, each pixel the mean of what it covers (its colours are premultiplied).
fn resized(picture: &Picture, (w, h): (u32, u32)) -> Picture {
    let (columns, rows) = (shares(picture.width, w), shares(picture.height, h));
    let width = picture.width as usize;
    let mut pixels = Vec::with_capacity(w as usize * h as usize);
    let mut alpha = Vec::with_capacity(w as usize * h as usize);
    for (y, down) in &rows {
        for (x, across) in &columns {
            let mut sum = [0.0f32; 4];
            for (j, wy) in down.iter().enumerate() {
                let line = (y + j) * width + x;
                for (i, wx) in across.iter().enumerate() {
                    let ([r, g, b], a) = (picture.pixels[line + i], picture.alpha[line + i]);
                    for (s, v) in sum.iter_mut().zip([r, g, b, a]) {
                        *s += f32::from(v) * wx * wy;
                    }
                }
            }
            let [r, g, b, a] = sum.map(|v| v.round() as u8);
            pixels.push([r, g, b]);
            alpha.push(a);
        }
    }
    Picture { width: w, height: h, pixels, alpha, corner: picture.corner }
}

pub(super) fn prepare(
    host: &Host, pool: &Arc<Mutex<Pool>>, output: Output, picture: &Picture, fit: Fit,
) -> Option<Arc<Prepared>> {
    let laid = (fit, picture.width, picture.height);
    let (x, w) = squeezed(fit.x, picture.width, output.seen.0, output.size.0);
    let (y, h) = squeezed(fit.y, picture.height, output.seen.1, output.size.1);
    let squeezed = ((w, h) != (picture.width, picture.height)).then(|| resized(picture, (w, h)));
    let picture = squeezed.as_ref().unwrap_or(picture);
    let fit = Fit { x, y, ..fit };
`],
["footprint, upload: Upload::default(), fit,\n    }))", "footprint, upload: Upload::default(), fit, laid,\n    }))"],
["        let f = panel.footprint.Footprint;\n        match place {\n            Place::Corner => room.reserve(output.position, panel.fit, f.Width, f.Height),\n            Place::Top => room.top_bottom = panel.fit.y + f.Height,", "        let (fit, w, h) = panel.laid;\n        match place {\n            Place::Corner => room.reserve(output.position, fit, w, h),\n            Place::Top => room.top_bottom = fit.y + h,"],
["footprint, upload: Upload::default(), fit }\n    }\n", `footprint, upload: Upload::default(), fit, laid: (fit, width, height) }
    }

    #[test]
    fn a_panel_is_squeezed_by_what_the_window_stretches() {
        // 1440x1080 seen at 1920x1080: three quarters across, all of the height.
        assert_eq!(squeezed(24, 420, 1920, 1440), (18, 315));
        assert_eq!(squeezed(24, 420, 1080, 1080), (24, 420));
        // It never leaves the output, whatever the rounding.
        for (from, to) in [(1920, 1440), (1920, 1080), (1920, 1280), (2560, 1080)] {
            for start in 0..40 {
                let (x, w) = squeezed(start, from - start, from, to);
                assert_eq!(x + w, to);
            }
        }
        for (from, to) in [(420u32, 315u32), (100, 57), (7, 7), (3, 2), (5, 1)] {
            let s = shares(from, to);
            assert_eq!(s.len(), to as usize);
            assert!(s.iter().all(|(first, w)| first + w.len() <= from as usize && (w.iter().sum::<f32>() - 1.0).abs() < 1e-4));
        }
        let flat = Picture { width: 40, height: 6, pixels: vec![[200, 100, 50]; 240], alpha: vec![255; 240], corner: 3 };
        let half = resized(&flat, (30, 6));
        assert_eq!((half.width, half.height, half.pixels.len(), half.alpha.len()), (30, 6, 180, 180));
        assert!(half.pixels.iter().all(|p| *p == [200, 100, 50]) && half.alpha.iter().all(|a| *a == 255), "a flat colour stays");
        let edge = Picture { width: 4, height: 1, pixels: vec![[0; 3], [0; 3], [255; 3], [255; 3]], alpha: vec![0, 0, 255, 255], corner: 0 };
        assert_eq!(resized(&edge, (2, 1)).alpha, [0, 255]);
        assert_eq!(resized(&edge, (1, 1)).alpha, [128]);
    }
`])
ed(O + 'places.rs',
["        let size = self.output.size;\n        let fit = match", "        let size = self.output.seen;\n        let fit = match"],
["    Some(SettingsTransform { size: output.size, fit: fit::settings(output.size, output.percent)? })", "    Some(SettingsTransform { size: output.seen, fit: fit::settings(output.seen, output.percent)? })"],
["        let compatible = |job: &Job| job.output.size == output.size\n", "        let compatible = |job: &Job| job.output.size == output.size && job.output.seen == output.seen\n"],
["            size: (1901, 1067), percent: 85,", "            size: (1901, 1067), seen: (1901, 1067), percent: 85,"],
["            size: (160, 90), percent: 100,", "            size: (160, 90), seen: (160, 90), percent: 100,"],
["Output { size: (1920, 1080), ..small }", "Output { size: (1920, 1080), seen: (1920, 1080), ..small }"],
["Output { size: (1920, 1080), percent: 100,", "Output { size: (1920, 1080), seen: (1920, 1080), percent: 100,"])
