use super::{Cpu, FrameGeneration, FrameWarp, Full, Lows, PerfView, Pipelines, Vram};
use crate::text::{self, Face, TextStyle};
use crate::{Pool, Rect, Size, count};

pub(super) const PAD: f32 = 16.0;
pub(super) const ROW: f32 = 19.0;
pub(super) const CAPTION: f32 = 6.0 + ROW;
pub(super) const LABEL: TextStyle = TextStyle::new(Face::SemiBold, 13.0);
pub(super) const VALUE: TextStyle = TextStyle::new(Face::Heading, 13.0);
pub(super) const TITLE: TextStyle = TextStyle::new(Face::Heading, 15.0);
pub(super) const COLUMN_GAP: f32 = 18.0;
pub(super) const POOL_LABEL_X: f32 = 15.0;
pub(super) const POOL_GAP: f32 = 4.0;

// Prefer two columns, but give long names such as "Ray Reconstruction"
// their own row. Reserve three digits so changing usage won't move rows.
pub(super) fn pool_rows(mut pools: &[Pool], width: f32) -> impl Iterator<Item = &[Pool]> {
    let column = (width - COLUMN_GAP) / 2.0;
    let available = column - POOL_LABEL_X - POOL_GAP - text::measure("100.0", VALUE);
    std::iter::from_fn(move || {
        if pools.is_empty() {
            return None;
        }
        let pair = pools.len() >= 2 && pools[..2].iter().all(|p| text::measure(&p.name, LABEL) <= available);
        let (row, rest) = pools.split_at(if pair { 2 } else { 1 });
        pools = rest;
        Some(row)
    })
}

/// A meter: its name, a bar and the figure on one row.
pub(super) const METER: f32 = 24.0;
/// The tiles of the rates.
pub(super) const TILE: f32 = 58.0;
pub(super) const TILE_GAP: f32 = 8.0;

pub(super) struct Layout<'a> {
    pub size: Size,
    pub blocks: Vec<(Rect, Block<'a>)>,
}

pub(super) enum Block<'a> {
    Header(&'a str),
    /// The compact strip: rates, times and a small graph side by side.
    Strip(Vec<Cell>, &'a PerfView),
    Rate { displayed: f32, real: Option<f32>, ms: Option<f32> },
    /// The new look: its name with the size and the generator beside it.
    Heading(String),
    /// The new look: figures of one size in columns of one width.
    Figures(Vec<Cell>),
    /// The new look: the frame times over the panel's whole width.
    Spark(&'a PerfView),
    Resolution(Option<([u32; 2], [u32; 2])>, Option<&'a FrameGeneration>),
    Graph(&'a PerfView),
    Lows(Lows),
    Limiter { heading: Vec<String>, tip: Vec<String>, urgent: bool },
    Meter { label: &'static str, value: String, fraction: Option<f32>, warn: bool },
    Line { label: &'static str, value: String, warn: bool },
    Memory(&'a Vram),
    Divider,
}

/// One figure of the compact strip over what it is. The width is that of the
/// widest figure expected, so a changing one moves nothing.
pub(super) struct Cell {
    pub value: String,
    pub label: &'static str,
    pub width: f32,
    pub main: bool,
}

/// The new look's figures: one size for all, so that they stand on one line.
pub(super) const FIGURE: TextStyle = TextStyle::new(Face::Heading, 34.0);
pub(super) const FIGURES: f32 = 50.0;

fn figures(view: &PerfView) -> Vec<Cell> {
    use crate::lang::tr;
    let cell = |value: String, label: &'static str, main: bool| Cell { value, label, width: 0.0, main };
    let whole = |v: f32| format!("{:.0}", v.clamp(0.0, 9999.0));
    let fg = view.frame_generation.as_ref();
    let mut all = Vec::with_capacity(4);
    if let Some(displayed) = fg.map(|f| f.fps).or(view.fps) {
        all.push(cell(whole(displayed), "FPS", true));
    }
    if let Some(real) = fg.and(view.fps) {
        all.push(cell(whole(real), tr("real FPS"), false));
    }
    if let Some(ms) = view.frame_ms.filter(|ms| ms.is_finite()) {
        all.push(cell(if ms < 9.95 { format!("{:.1}", ms.max(0.0)) } else { whole(ms) }, "ms", false));
    }
    if let Some(lows) = view.lows.filter(|_| fg.is_none() && view.full.is_none()) {
        all.push(cell(super::draw::low(lows.one_percent_ms), tr("1% low ").trim_end(), false));
    }
    all
}

pub(super) const STRIP: f32 = 52.0;
pub(super) const STRIP_GRAPH: f32 = 128.0;
pub(super) const CELL_GAP: f32 = 15.0;
pub(super) const CELL: TextStyle = TextStyle::new(Face::Heading, 17.0);
pub(super) const CELL_MAIN: TextStyle = TextStyle::new(Face::Heading, 32.0);
pub(super) const CELL_LABEL: TextStyle = TextStyle::new(Face::SemiBold, 11.5);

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

    /// The new look, short or with everything.
    fn plain(view: &'a PerfView) -> Self {
        let full = view.full.as_deref();
        let width = if full.is_some() { 316.0 } else { 290.0 };
        let mut layout = Self { size: Size::new(width, 0.0), blocks: Vec::with_capacity(20) };
        if full.is_some() {
            let size = view.render.map(|([w, h], _)| format!("{w}×{h}"));
            let made = view.frame_generation.as_ref().map(super::draw::badge);
            layout.push(12.0, ROW, Block::Heading([size, made].into_iter().flatten().collect::<Vec<_>>().join(" · ")));
        }
        let figures = figures(view);
        if !figures.is_empty() {
            layout.push(12.0, FIGURES, Block::Figures(figures));
        }
        if !view.frames_ms.is_empty() {
            layout.push(10.0, if full.is_some() { 60.0 } else { 48.0 }, Block::Spark(view));
        }
        if let Some(full) = full {
            if let Some(lows) = view.lows {
                layout.push(10.0, ROW * 2.0, Block::Lows(lows));
            }
            layout.resources(full);
            if let Some(warp) = &full.frame_warp {
                layout.warp(warp);
            }
        }
        if let Some(limit) = &view.limiter {
            let under_graph = matches!(layout.blocks.last(), Some((_, Block::Spark(_))));
            layout.limiter(limit, full.is_none(), if under_graph { 0.0 } else { 12.0 });
        }
        if let Some(full) = full {
            layout.pipelines(full.pipelines);
            layout.size.height += 14.0;
        } else if !matches!(layout.blocks.last(), Some((_, Block::Spark(_) | Block::Limiter { .. }))) {
            layout.size.height += 12.0;
        }
        layout
    }

    pub fn new(view: &'a PerfView) -> Self {
        if view.plain {
            return Self::plain(view);
        }
        let Some(full) = view.full.as_deref() else { return Self::compact(view) };
        let width = 330.0;
        let mut layout = Self { size: Size::new(width, 0.0), blocks: Vec::with_capacity(20) };
        layout.push(12.0, ROW, Block::Header(&view.version));
        let fg = view.frame_generation.as_ref();
        if let Some(displayed) = fg.map(|f| f.fps).or(view.fps) {
            let ms = view.frame_ms.filter(|ms| ms.is_finite());
            layout.push(12.0, TILE, Block::Rate { displayed, real: fg.and(view.fps), ms });
        }
        if view.render.is_some() || fg.is_some() {
            layout.push(9.0, ROW, Block::Resolution(view.render, fg));
        }
        layout.resources(full);
        if let Some(warp) = &full.frame_warp {
            layout.warp(warp);
        }
        if !view.frames_ms.is_empty() {
            layout.push(12.0, CAPTION + 72.0, Block::Graph(view));
        }
        if let Some(lows) = view.lows {
            layout.push(9.0, ROW * 2.0, Block::Lows(lows));
        }
        if let Some(limit) = &view.limiter {
            layout.limiter(limit, false, 10.0);
        }
        layout.pipelines(full.pipelines);
        layout.size.height += 14.0;
        layout
    }

    fn push(&mut self, gap: f32, height: f32, block: Block<'a>) {
        let inset = match block {
            Block::Graph(_) | Block::Spark(_) | Block::Limiter { .. } => 0.0,
            Block::Strip(..) => 0.0,
            _ => PAD,
        };
        let rect = Rect::new(inset, self.size.height + gap, self.size.width - 2.0 * inset, height);
        self.blocks.push((rect, block));
        self.size.height = rect.bottom();
    }

    fn line(&mut self, gap: f32, label: &'static str, value: String, warn: bool) {
        let label = crate::lang::tr(label);
        self.push(gap, ROW, Block::Line { label, value, warn });
    }

    fn meter(&mut self, label: &'static str, value: String, fraction: Option<f32>, warn: bool) {
        let label = crate::lang::tr(label);
        let gap = if matches!(self.blocks.last(), Some((_, Block::Meter { .. }))) { 0.0 } else { 10.0 };
        self.push(gap, METER, Block::Meter { label, value, fraction, warn });
    }

    fn resources(&mut self, full: &'a Full) {
        if let Some(gpu) = full.gpu_percent {
            self.meter("GPU", percent(gpu), Some(gpu / 100.0), false);
        }
        if let Some(Cpu { own, pc, busiest_thread }) = full.cpu {
            self.meter("CPU", percent(own), Some(own / 100.0), own >= 90.0);
            if pc >= 90.0 || pc - own >= 20.0 {
                self.meter("Whole PC", percent(pc), Some(pc / 100.0), pc >= 90.0);
            }
            if let Some(thread) = busiest_thread {
                self.meter("Top thread", percent(thread), Some(thread / 100.0), thread >= 90.0);
            }
        }
        let ram = (full.ram_total > 0).then(|| full.ram as f32 / full.ram_total as f32);
        self.meter("RAM", format!("{:.1} GB", gb(full.ram)), ram, ram.is_some_and(|f| f >= 1.0));
        if let Some(mb) = full.copied_mb {
            self.line(9.0, "Copied per frame", format!("{mb:.1} MB"), false);
        }
        if let Some(vram) = &full.vram {
            let rows = pool_rows(&vram.pools, self.size.width - 2.0 * PAD).count() as f32;
            let legend = if rows > 0.0 { 8.0 + rows * (ROW + 1.0) - 1.0 } else { 0.0 };
            self.push(12.0, ROW + 6.0 + 8.0 + legend, Block::Memory(vram));
            if vram.budget > 0 && vram.target.is_some_and(|target| target > 0 && target != vram.budget) {
                self.line(4.0, "Windows budget", format!("{:.1} GB", gb(vram.budget)), vram.used > vram.budget);
            }
        }
        if let Some((used, budget)) = full.shared.filter(|&(used, _)| used > 0) {
            let value = if budget > 0 {
                crate::lang::pick(format!("{:.1} of {:.1} GB", gb(used), gb(budget)), || format!("{:.1} / {:.1} GB", gb(used), gb(budget)))
            } else {
                format!("{:.1} GB", gb(used))
            };
            self.line(4.0, "Shared memory", value, budget > 0 && used >= budget);
        }
    }

    fn warp(&mut self, warp: &FrameWarp) {
        match warp {
            FrameWarp::Note { text, problem } => {
                let width = self.size.width - 2.0 * PAD;
                if text::measure(text, VALUE) + text::measure(crate::lang::tr("Reflex Frame Warp"), LABEL) + 10.0 <= width {
                    self.line(9.0, "Reflex Frame Warp", text.clone(), *problem);
                } else {
                    self.line(9.0, "Reflex Frame Warp", String::new(), false);
                    for line in text::wrap(text, VALUE, width, 2) {
                        self.line(0.0, "", line, *problem);
                    }
                }
            }
            FrameWarp::Active { input_age_ms, gpu_ms, degrees } => {
                self.line(9.0, "Reflex Frame Warp", format!("{degrees:.1}°"), false);
                self.line(1.0, "Input age", format!("{input_age_ms:.1} ms"), false);
                self.line(1.0, "Warp GPU time", format!("{gpu_ms:.2} ms"), false);
            }
        }
    }

    fn pipelines(&mut self, p: Pipelines) {
        self.push(9.0, 1.0, Block::Divider);
        self.line(9.0, "Pipelines", crate::lang::pick(format!("{} ready", count(p.ready)), || format!("已就绪 {}", count(p.ready))), false);
        if p.making > 0 || p.queued > 0 {
            let progress = crate::lang::pick(format!("{} building, {} queued", count(p.making), count(p.queued)),
                || format!("编译 {}，排队 {}", count(p.making), count(p.queued)));
            self.line(1.0, "In progress", progress, false);
        }
    }
}

// Balance short, two-line advice like the launcher does.
fn wrap_tip(tip: &str, width: f32) -> Vec<String> {
    let lines = text::wrap(tip, LABEL, width, 3);
    if lines.len() != 2 {
        return lines;
    }
    let mut best = width;
    let mut split = None;
    for (i, _) in tip.match_indices(' ') {
        let left = text::measure(&tip[..i], LABEL);
        if left > width {
            break;
        }
        let longest = left.max(text::measure(&tip[i + 1..], LABEL));
        if longest < best {
            best = longest;
            split = Some(i);
        }
    }
    match split {
        Some(i) => vec![tip[..i].to_owned(), tip[i + 1..].to_owned()],
        None => lines,
    }
}

pub(super) fn gb(bytes: u64) -> f64 {
    bytes as f64 / (1u64 << 30) as f64
}

fn percent(value: f32) -> String {
    format!("{:.0}%", value.clamp(0.0, 100.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_legend_keeps_long_names_and_bar_order() {
        let pools = ["Streamed", "Textures", "Ray Reconstruction", "Frame generation", "Ray tracing", "Other"]
            .map(|name| Pool { name: name.into(), bytes: 1 << 30 });
        let width = 330.0 - 2.0 * PAD;
        let rows: Vec<_> = pool_rows(&pools, width).collect();
        assert_eq!(rows, [&pools[..2], &pools[2..3], &pools[3..4], &pools[4..]]);
        for row in rows {
            let column = if row.len() == 1 { width } else { (width - COLUMN_GAP) / 2.0 };
            for pool in row {
                let used = POOL_LABEL_X + text::measure(&pool.name, LABEL) + POOL_GAP + text::measure("100.0", VALUE);
                assert!(used <= column);
            }
        }
    }
}
