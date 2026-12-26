// The in-game panels: F10 with its tabs down the left side, F9 as a strip (compact) or tiles (full), our mark and colours. Run once.
import { readFileSync, writeFileSync } from 'node:fs'
const O = process.argv[2] + '/crates/larp-overlay/src/'
const read = f => readFileSync(f, 'utf8').replaceAll('\r\n', '\n')
const once = (f, pairs, base = O) => { let t = read(base + f); for (const [a, b] of pairs) { const n = t.split(a).length - 1; if (n !== 1) throw new Error(`${f}: ${n} places for: ${a.slice(0, 90)}`); t = t.replace(a, () => b) } writeFileSync(base + f, t) }
const cut = (f, a, b, put) => { const t = read(O + f), i = t.indexOf(a), j = t.indexOf(b, i); if (i < 0 || j < 0) throw new Error(`${f}: no block ${a}`); writeFileSync(O + f, t.slice(0, i) + put + t.slice(j)) }

// ---- colours: the launcher's own theme (its test compares the two)
{ let t = read(O + 'theme.rs'); const i = t.indexOf('pub const EMBER'), j = t.indexOf('const OBSIDIAN'); let b = t.slice(i, j)
  for (const [k, v] of Object.entries({ bg: '0a0a0b', panel: '121214', surface: '1a1a1d', hover: '242428', line: '29292e', line_strong: '45454d', fg: 'f4f4f5', muted: 'a6a6ae', subtle: '72727b', accent: 'e42539', on_accent: 'ffffff', danger: 'ff8f86' })) { const r = new RegExp(`(\\n        ${k}: Rgb::hex\\()0x[0-9a-f]{6}`); if (!r.test(b)) throw new Error(k); b = b.replace(r, `$10x${v}`) }
  writeFileSync(O + 'theme.rs', t.slice(0, i) + b + t.slice(j)) }

// ---- the mark: two shapes, no square
cut('widgets.rs', '/// The VODKA mark, a rounded square', 'const CAP_STYLE', `/// The ProjectVice mark in a square \`size\` wide: a light and an accent half.
pub fn logo(canvas: &mut Canvas, theme: &Theme, at: Point, size: f32) {
    const LIGHT: &[(f32, f32)] = &[(38.0, 56.0), (92.0, 56.0), (127.0, 156.0), (110.0, 206.0), (99.0, 206.0)];
    const RED: &[(f32, f32)] = &[
        (117.0, 206.0), (169.0, 56.0), (226.0, 56.0), (213.0, 82.0), (181.0, 82.0), (174.0, 101.0), (204.0, 101.0),
        (191.0, 127.0), (165.0, 127.0), (158.0, 146.0), (182.0, 146.0), (152.0, 206.0),
    ];
    if !size.is_finite() || size <= 0.0 {
        return;
    }
    // 188 wide and 150 high in the drawing, centred in the square.
    let scale = size / 188.0;
    let y = at.y + (size - 150.0 * scale) / 2.0;
    for (shape, colour) in [(LIGHT, theme.fg), (RED, theme.accent)] {
        let points: Vec<_> = shape.iter().map(|&(px, py)| Point::new(at.x + (px - 38.0) * scale, y + (py - 56.0) * scale)).collect();
        canvas.polygon(&points, colour);
    }
}

`)

// ---- F10
once('settings.rs', [['pub const SIZE: Size = Size::new(1060.0, 630.0);', 'pub const SIZE: Size = Size::new(1180.0, 640.0);']])
cut('settings/layout.rs', 'pub(super) const EDGE: f32', 'pub(super) const TITLE: TextStyle', `/// The tabs' column down the left side, and where the page beside it starts.
pub(super) const RAIL: Rect = Rect::new(0.0, 0.0, 196.0, SIZE.height);
pub(super) const EDGE: f32 = 26.0;
pub(super) const PAGE: f32 = RAIL.width + EDGE;
pub(super) const PANEL: Rect = Rect::new(0.0, 0.0, SIZE.width, SIZE.height);
pub(super) const LEAD: Rect = Rect::new(PAGE, 0.0, SIZE.width - PAGE - EDGE, 68.0);
const FOOT_HEIGHT: f32 = 48.0;
pub(super) const FOOT: Rect = Rect::new(RAIL.width, SIZE.height - FOOT_HEIGHT, SIZE.width - RAIL.width, FOOT_HEIGHT);
pub(super) const LOGO: Rect = Rect::new(18.0, 20.0, 34.0, 34.0);
const TAB_HEIGHT: f32 = 42.0;
const TAB_TOP: f32 = 84.0;
pub(super) const CLOSE: Rect = Rect::new(12.0, SIZE.height - 54.0, RAIL.width - 24.0, 40.0);
pub(super) const TAB: TextStyle = TextStyle::new(Face::SemiBold, 16.0);
`)
cut('settings/layout.rs', 'pub(super) fn tabs(view', 'const CARD_WIDTH', `pub(super) fn tabs(view: &SettingsView) -> impl Iterator<Item = (usize, Rect)> + '_ {
    const GAP: f32 = 4.0;
    // Many tabs share the height above the close button.
    let room = (CLOSE.y - 40.0 - TAB_TOP) / view.tabs.len().max(1) as f32;
    let pitch = (TAB_HEIGHT + GAP).min(room);
    (0..view.tabs.len()).map(move |i| {
        (i, Rect::new(CLOSE.x, TAB_TOP + i as f32 * pitch, CLOSE.width, pitch - GAP))
    })
}

/// Where a tab's name starts.
pub(super) const TAB_INSET: f32 = 18.0;

`)
once('settings/layout.rs', [
  ['const LIST_X: f32 = 12.0;', 'const LIST_X: f32 = PAGE - 14.0;'],
  ['pub(super) const LABEL_X: f32 = EDGE;', 'pub(super) const LABEL_X: f32 = PAGE;'],
  ['notes = wrap(note, NOTE, 552.0, 8);', 'notes = wrap(note, NOTE, 540.0, 8);'],
  ['pub(super) fn slab(tab: Rect) -> Rect {\n    Rect { x: tab.x + 3.0, width: (tab.width - 6.0).max(0.0), ..tab }\n}\n\n', ''],
  ['    if at.y < LEAD.y {\n        return', '    if at.x < RAIL.right() {\n        return'],
])
cut('settings/draw.rs', 'fn header(c: &mut Canvas', 'fn list(c: &mut Canvas', `/// The left column: the mark, the pages one under another, and the way out.
fn rail(c: &mut Canvas, t: &Theme, view: &SettingsView) {
    c.surface(RAIL, 0.0, t.panel);
    c.fill(Rect::new(RAIL.right() - 1.0, 0.0, 1.0, RAIL.height), t.line);
    widgets::logo(c, t, Point::new(LOGO.x, LOGO.y), LOGO.width);
    let brand = TextStyle::new(Face::Heading, 17.0);
    text(c, LOGO.right() + 11.0, LOGO.center().y, "ProjectVice", brand, t.fg);
    for (i, rect) in tabs(view) {
        let hover = view.hover == Some(Target::Tab(i));
        let colour = if i == view.tab {
            c.rounded(rect, 8.0, t.panel.mix(t.accent, 0.2));
            c.rounded(Rect::new(rect.x, rect.y + 9.0, 3.0, rect.height - 18.0), 1.5, t.accent);
            t.fg
        } else if hover {
            c.rounded(rect, 8.0, t.surface);
            t.fg
        } else {
            t.muted
        };
        let name = fit(&view.tabs[i], TAB, rect.width - TAB_INSET - 8.0);
        text(c, rect.x + TAB_INSET, rect.center().y, &name, TAB, colour);
    }
    let version = TextStyle::new(Face::Regular, 12.5);
    let y = CLOSE.y - 16.0;
    text(c, CLOSE.x + TAB_INSET, y, &fit(&view.version, version, CLOSE.width - TAB_INSET), version, t.muted);
    let hover = view.hover == Some(Target::Close);
    c.rounded(CLOSE, 8.0, if hover { t.hover } else { t.surface });
    let style = TextStyle::new(Face::SemiBold, 15.0);
    let y = CLOSE.center().y;
    text(c, CLOSE.x + TAB_INSET, y, &super::labels().close, style, if hover { t.fg } else { t.muted });
    widgets::key_cap(c, t, Point::new(CLOSE.right() - 46.0, y), "Esc");
}

fn lead(c: &mut Canvas, t: &Theme, view: &SettingsView) {
    c.fill(rule(LEAD.x, LEAD.bottom() - 1.0, LEAD.right()), t.line);
    let middle = LEAD.center().y;
    let mut width = LEAD.width;
    if let Some(fps) = view.fps.filter(|v| v.is_finite() && *v >= 0.0) {
        let unit = TextStyle::new(Face::Bold, 13.0);
        let number = TextStyle::new(Face::Bold, 30.0);
        let y = baseline(middle, number);
        let unit_x = LEAD.right() - measure("FPS", unit);
        let digits = format!("{fps:.0}");
        let x = unit_x - 6.0 - measure(&digits, number);
        c.text(Point::new(x, y), &digits, number, t.fg);
        c.text(Point::new(unit_x, y), "FPS", unit, t.accent);
        width = x - LEAD.x - 16.0;
    }
    if let Some(limit) = &view.limiter {
        let mut detail = String::new();
        for s in [&limit.figure, &limit.tip].into_iter().flatten().filter(|s| !s.is_empty()) {
            if !detail.is_empty() {
                detail.push(' ');
            }
            detail.push_str(s);
            if !s.ends_with(['.', '!', '?']) {
                detail.push('.');
            }
        }
        let y = if detail.is_empty() { middle } else { middle - 9.5 };
        let colour = if limit.urgent { t.warn } else { t.fg };
        text(c, LEAD.x, y, &fit(&limit.headline, TITLE, width), TITLE, colour);
        text(c, LEAD.x, middle + 11.5, &fit(&detail, NOTE, width), NOTE, t.muted);
    } else if let Some(name) = view.tabs.get(view.tab) {
        // Nothing to report: the page's name, so the bar is never blank.
        let style = TextStyle::new(Face::Heading, 21.0);
        text(c, LEAD.x, middle, &fit(name, style, width), style, t.fg);
    }
}

`)
once('settings/draw.rs', [
  ['    header(&mut canvas, theme, view);\n', '    rail(&mut canvas, theme, view);\n'],
  ['    canvas.outline(PANEL, 10.0, 1.0, theme.line);\n    canvas.finish(10.0)', '    canvas.outline(PANEL, 14.0, 1.0, theme.line);\n    canvas.finish(14.0)'],
  ['    if selected {\n        c.surface(rect, 8.0, t.surface);\n    }', '    if selected {\n        c.surface(rect, 8.0, t.surface);\n        c.rounded(Rect::new(rect.x, rect.y + 11.0, 3.0, rect.height - 22.0), 1.5, t.accent);\n    }'],
  ['    c.surface(FOOT, 0.0, t.panel);\n    c.fill(rule(FOOT.x, FOOT.y, FOOT.right()), t.line);', '    c.fill(rule(LEAD.x, FOOT.y, LEAD.right()), t.line);'],
  ['    let version = fit(&format!("VODKA-RDNA {}", view.version), style, 240.0);\n    let left = EDGE + text(c, EDGE, y, &version, style, t.muted) + 22.0;\n', '    let left = LEAD.x;\n'],
])
once('settings/tests.rs', [
  ['    let mut right = LOGO.right();\n    for (i, rect) in tabs(&view) {\n        assert!(rect.x >= right && rect.right() <= CLOSE.x);\n        assert!(measure(&view.tabs[i], TAB) <= rect.inset(5.0).width);', '    let mut below = LOGO.bottom();\n    for (i, rect) in tabs(&view) {\n        assert!(rect.y >= below && rect.bottom() <= CLOSE.y && rect.right() < RAIL.right());\n        assert!(measure(&view.tabs[i], TAB) <= rect.width - TAB_INSET - 8.0);'],
  ['        right = rect.right();\n', '        below = rect.bottom();\n'],
])

// ---- F9: compact is one strip of cells; full keeps its column, with the meters as tiles
once('perf/layout.rs', [
  ['    Header(&\'a str),\n', "    Header(&'a str),\n    /// The compact strip: rates, times and a small graph side by side.\n    Strip(Vec<Cell>, &'a PerfView),\n"],
  ["impl<'a> Layout<'a> {\n    pub fn new(view: &'a PerfView) -> Self {\n        let full = view.full.as_deref();\n        let width = if full.is_some() { 316.0 } else { 280.0 };", `/// One figure of the compact strip over what it is. The width is that of the
/// widest figure expected, so a changing one moves nothing.
pub(super) struct Cell {
    pub value: String,
    pub label: &'static str,
    pub width: f32,
    pub main: bool,
}

pub(super) const STRIP: f32 = 52.0;
pub(super) const STRIP_GRAPH: f32 = 128.0;
pub(super) const CELL_GAP: f32 = 15.0;
pub(super) const CELL: TextStyle = TextStyle::new(Face::Bold, 17.0);
pub(super) const CELL_MAIN: TextStyle = TextStyle::new(Face::Bold, 30.0);
pub(super) const CELL_LABEL: TextStyle = TextStyle::new(Face::Regular, 12.0);

fn cells(view: &PerfView) -> Vec<Cell> {
    use crate::lang::tr;
    let mut cells = Vec::with_capacity(5);
    let mut push = |value: String, label: &'static str, widest: &str, main: bool| {
        let style = if main { CELL_MAIN } else { CELL };
        let figure = text::measure(widest, style).max(text::measure(&value, style));
        // The main figure has its unit beside it, the others their label below.
        let width = if main { figure + 6.0 + text::measure(label, VALUE) } else { figure.max(text::measure(label, CELL_LABEL)) };
        cells.push(Cell { value, label, width: width.ceil(), main });
    };
    let digits = |fps: f32| format!("{:.0}", fps.clamp(0.0, 9999.0));
    let fg = view.frame_generation.as_ref();
    if let Some(displayed) = fg.map(|f| f.fps).or(view.fps) {
        push(digits(displayed), "FPS", "000", true);
    }
    if let (Some(fg), Some(real)) = (fg, view.fps) {
        push(digits(real), tr("real FPS"), "000", false);
        push(super::draw::ratio(fg.ratio), super::draw::backend(&fg.backend), "0x", false);
    }
    if let Some(ms) = view.frame_ms.filter(|ms| ms.is_finite()) {
        push(format!("{:.1}", ms.clamp(0.0, 9999.0)), "ms", "00.0", false);
    }
    if let Some(lows) = view.lows {
        push(super::draw::low(lows.one_percent_ms), tr("1% low "), "000", false);
    }
    cells
}

impl<'a> Layout<'a> {
    /// One strip, and under it the warning there is, if any.
    fn compact(view: &'a PerfView) -> Self {
        let cells = cells(view);
        let graph = if view.frames_ms.is_empty() { 0.0 } else { STRIP_GRAPH };
        let width = (cells.iter().map(|c| c.width + CELL_GAP * 2.0).sum::<f32>() + graph + 4.0).max(150.0);
        let mut layout = Self { size: Size::new(width, 0.0), blocks: Vec::with_capacity(2) };
        layout.push(0.0, STRIP, Block::Strip(cells, view));
        if let Some(limit) = &view.limiter {
            layout.limiter(limit, true, 0.0);
        }
        layout
    }

    fn limiter(&mut self, limit: &crate::Limiter, figure: bool, gap: f32) {
        let width = self.size.width - 2.0 * PAD;
        // The compact panel has no memory meters to explain a warning.
        let headline = limit.figure.as_ref().filter(|_| figure).map(|figure| format!("{}, {figure}", limit.headline));
        let heading = text::wrap(headline.as_deref().unwrap_or(&limit.headline), TITLE, width, 2);
        let tip = limit.tip.as_deref().filter(|s| !s.is_empty()).map(|s| wrap_tip(s, width)).unwrap_or_default();
        let height = 9.0 + ROW * (heading.len() + tip.len()) as f32 + 10.0;
        self.push(gap, height, Block::Limiter { heading, tip, urgent: limit.urgent });
    }

    pub fn new(view: &'a PerfView) -> Self {
        let Some(full) = view.full.as_deref() else { return Self::compact(view) };
        let width = 330.0;`],
  ["        if full.is_some() {\n            if !view.frames_ms.is_empty() {\n                layout.push(10.0, CAPTION + 80.0, Block::Graph(view));\n            }\n            if let Some(lows) = view.lows {\n                layout.push(9.0, ROW * 2.0, Block::Lows(lows));\n            }\n        }\n", "        if !view.frames_ms.is_empty() {\n            layout.push(10.0, CAPTION + 80.0, Block::Graph(view));\n        }\n        if let Some(lows) = view.lows {\n            layout.push(9.0, ROW * 2.0, Block::Lows(lows));\n        }\n"],
  ["            _ => PAD,\n        };", "            Block::Strip(..) => 0.0,\n            _ => PAD,\n        };"],
  ["        let gap = if matches!(self.blocks.last(), Some((_, Block::Meter { .. }))) { 3.0 } else { 11.0 };\n        self.push(gap, ROW, Block::Meter { label, value, fraction, warn });", `        let width = (self.size.width - 2.0 * PAD - TILE_GAP) / 2.0;
        let block = Block::Meter { label, value, fraction, warn };
        // Two tiles a row: the second goes beside a first that is alone.
        if let Some((last, Block::Meter { .. })) = self.blocks.last() {
            let last = *last;
            if last.x == PAD {
                self.blocks.push((Rect { x: PAD + width + TILE_GAP, ..last }, block));
                return;
            }
            self.push(TILE_GAP, TILE, block);
        } else {
            self.push(12.0, TILE, block);
        }
        if let Some((rect, _)) = self.blocks.last_mut() {
            rect.width = width;
        }`],
  ['pub(super) struct Layout<', '/// A meter\'s tile, two to a row.\npub(super) const TILE: f32 = 46.0;\nconst TILE_GAP: f32 = 8.0;\n\npub(super) struct Layout<'],
  ['self.line(3.0, "Copied per frame"', 'self.line(9.0, "Copied per frame"'],
])
cut('perf/layout.rs', '        if let Some(limit) = &view.limiter {\n            let width = width - 2.0 * PAD;', '    fn push(&mut self', `        if let Some(limit) = &view.limiter {
            layout.limiter(limit, false, 10.0);
        }
        layout.resources(full);
        if let Some(warp) = &full.frame_warp {
            layout.warp(warp);
        }
        layout.pipelines(full.pipelines);
        layout.size.height += 14.0;
        layout
    }

`)
once('perf/draw.rs', [
  ['use super::layout::{Block, COLUMN_GAP, LABEL, Layout, PAD, POOL_GAP, POOL_LABEL_X, ROW, TITLE, VALUE, gb, pool_rows};', 'use super::layout::{Block, CELL, CELL_GAP, CELL_LABEL, CELL_MAIN, COLUMN_GAP, Cell, LABEL, Layout, PAD, POOL_GAP, POOL_LABEL_X, ROW, TITLE, VALUE, gb, pool_rows};'],
  ['use super::{FrameGeneration, Lows, Vram, graph};', 'use super::{FrameGeneration, Lows, PerfView, Vram, graph};'],
  ['                    let brand = TextStyle::new(Face::ItalicBlack, 15.0);\n                    let end = left(&mut canvas, r.x + ROW + 7.0, y, "VODKA-RDNA", brand, t.fg);', '                    let brand = TextStyle::new(Face::Heading, 15.0);\n                    let end = left(&mut canvas, r.x + ROW + 8.0, y, "ProjectVice", brand, t.fg);'],
  ['                Block::Rate { displayed, real } =>', '                Block::Strip(cells, view) => strip(&mut canvas, t, r, cells, view),\n                Block::Rate { displayed, real } =>'],
  ['                    let bar = Rect::new(r.x + 106.0, y - 2.5, r.width - 106.0 - 72.0, 5.0);\n', '                    canvas.surface(r, 7.0, t.panel);\n                    canvas.outline(r, 7.0, 1.0, if warn { t.warn } else { t.line });\n                    let bar = Rect::new(r.x + 11.0, r.bottom() - 13.0, r.width - 22.0, 5.0);\n                    let y = r.y + 16.0;\n'],
  ['                    left(&mut canvas, r.x, y, label, LABEL, t.muted);\n                    let colour = if warn { t.warn } else { t.fg };\n                    right(&mut canvas, r.right(), y, &fit(&value, VALUE, 62.0), VALUE, colour);', '                    let value = fit(&value, VALUE, 62.0);\n                    let colour = if warn { t.warn } else { t.fg };\n                    let end = right(&mut canvas, bar.right(), y, &value, VALUE, colour);\n                    left(&mut canvas, bar.x, y, &fit(label, LABEL, end - bar.x - 6.0), LABEL, t.muted);'],
  ['fn rate(c: &mut Canvas', `/// The compact panel: an accent edge, the rate, then a cell for each figure and the frame times.
fn strip(c: &mut Canvas, t: &Theme, r: Rect, cells: Vec<Cell>, view: &PerfView) {
    let mut x = r.x + 4.0;
    for (i, cell) in cells.into_iter().enumerate() {
        if i > 0 {
            c.fill(Rect::new(x, r.y + 13.0, 1.0, r.height - 26.0), t.line_strong);
        }
        let start = x + CELL_GAP;
        if cell.main {
            let end = left(c, start, r.center().y, &cell.value, CELL_MAIN, t.fg);
            let base = baseline(r.center().y, CELL_MAIN);
            c.text(Point::new(end + 6.0, base), cell.label, VALUE, t.accent);
        } else {
            left(c, start, r.y + 18.5, &cell.value, CELL, t.fg);
            left(c, start, r.y + 36.5, cell.label.trim_end(), CELL_LABEL, t.muted);
        }
        x = start + cell.width + CELL_GAP;
    }
    if !view.frames_ms.is_empty() {
        graph::spark(c, t, Rect::new(x, r.y, r.right() - x, r.height), view);
    }
    c.fill(Rect::new(r.x, r.y, 4.0, r.height), t.accent);
}

fn rate(c: &mut Canvas`],
  ['fn badge(fg: &FrameGeneration) -> String {\n    let backend = if fg.backend.is_empty() { tr("Frame gen") } else { &fg.backend };\n    let ratio = fg.ratio;\n    let nearest = ratio.round();\n    if (nearest - 0.15..=nearest + 0.15).contains(&ratio) {\n        format!("{backend} {nearest:.0}x")\n    } else {\n        format!("{backend} {ratio:.1}x")\n    }\n}', `/// "2x"; one decimal only away from a whole multiplier.
pub(super) fn ratio(ratio: f32) -> String {
    let nearest = ratio.round();
    if (nearest - 0.15..=nearest + 0.15).contains(&ratio) { format!("{nearest:.0}x") } else { format!("{ratio:.1}x") }
}

/// The generator's name for the strip, whose labels live as long as the program.
pub(super) fn backend(name: &str) -> &'static str {
    ["XeSS", "FSR", "DLSS", "MVFG"].into_iter().find(|known| name.eq_ignore_ascii_case(known)).unwrap_or(tr("Frame gen"))
}

fn badge(fg: &FrameGeneration) -> String {
    let backend = if fg.backend.is_empty() { tr("Frame gen") } else { &fg.backend };
    format!("{backend} {}", ratio(fg.ratio))
}`],
])
once('perf/graph.rs', [
  ['pub(super) fn draw(c: &mut Canvas, t: &Theme, r: Rect, view: &PerfView) {\n    c.surface(r, 0.0, t.panel);\n    caption(c, t, r, view);\n    let axis = if view.full.is_some() { AXIS } else { 0.0 };\n    let plot = Rect::new(r.x + axis, r.y + CAPTION, r.width - axis, r.height - CAPTION);\n', `pub(super) fn draw(c: &mut Canvas, t: &Theme, r: Rect, view: &PerfView) {
    c.surface(r, 0.0, t.panel);
    caption(c, t, r, view);
    plot(c, t, Rect::new(r.x + AXIS, r.y + CAPTION, r.width - AXIS, r.height - CAPTION), view, true);
}

/// The frame times alone, for the compact strip.
pub(super) fn spark(c: &mut Canvas, t: &Theme, r: Rect, view: &PerfView) {
    c.surface(r, 0.0, t.panel);
    plot(c, t, Rect::new(r.x, r.y + 8.0, r.width, r.height - 8.0), view, false);
}

fn plot(c: &mut Canvas, t: &Theme, plot: Rect, view: &PerfView, axis: bool) {
`],
  ['    if view.full.is_some() {\n        let mut previous', '    if axis {\n        let mut previous'],
])
cut('perf/graph.rs', '    let mut end = r.right() - PAD;\n', '}\n\npub(super) fn draw', `    let end = r.right() - PAD;
    if let Some(ms) = view.frame_ms {
        right(c, end, y, &fit(&format!("{ms:.1} ms"), VALUE, end - start - 10.0), VALUE, t.fg);
    }
`)
once('perf/graph.rs', [['use super::draw::{left, low, right};', 'use super::draw::{left, right};']])
console.log('in-game panels changed')
