use super::layout::{Block, FIGURE, TILE_GAP, CELL, CELL_GAP, CELL_LABEL, CELL_MAIN, COLUMN_GAP, Cell, LABEL, Layout, PAD, POOL_GAP, POOL_LABEL_X, ROW, TITLE, VALUE, gb, pool_rows};
use super::{FrameGeneration, Lows, PerfView, Vram, graph};
use crate::text::{Face, TextStyle, baseline, fit, measure};
use crate::{Canvas, Picture, Point, Rect, Rgb, Theme, widgets};
use crate::lang::tr;

impl Layout<'_> {
    pub fn draw(self, t: &Theme, scale: f32, opacity: u32) -> Picture {
        let mut canvas = Canvas::panel(self.size, scale, t.bg, opacity);
        for (r, block) in self.blocks {
            let y = r.center().y;
            match block {
                Block::Header(version) => {
                    widgets::logo(&mut canvas, t, Point::new(r.x, r.y), ROW);
                    let brand = TextStyle::new(Face::Heading, 15.0);
                    let end = left(&mut canvas, r.x + ROW + 8.0, y, "ProjectVice", brand, t.fg);
                    let version = fit(version, VALUE, r.right() - end - 10.0);
                    right(&mut canvas, r.right(), y, &version, VALUE, t.muted);
                }
                Block::Heading(text) => {
                    widgets::logo(&mut canvas, t, Point::new(r.x, r.y), ROW);
                    let end = left(&mut canvas, r.x + ROW + 8.0, y, "ProjectVice", TITLE, t.fg);
                    right(&mut canvas, r.right(), y, &fit(&text, LABEL, r.right() - end - 12.0), LABEL, t.muted);
                }
                Block::Figures(cells) => figures(&mut canvas, t, r, &cells),
                Block::Spark(view) => graph::spark(&mut canvas, t, r, view),
                Block::Strip(cells, view) => strip(&mut canvas, t, r, cells, view),
                Block::Rate { displayed, real, ms } => rate(&mut canvas, t, r, displayed, real, ms),
                Block::Resolution(render, fg) => resolution(&mut canvas, t, r, render, fg),
                Block::Graph(view) => graph::draw(&mut canvas, t, r, view),
                Block::Lows(lows) => trio(&mut canvas, t, r, lows),
                Block::Limiter { heading, tip, urgent } => {
                    canvas.surface(r, 0.0, t.surface);
                    let mut middle = r.y + 9.0 + ROW / 2.0;
                    for line in heading {
                        left(&mut canvas, PAD, middle, &line, TITLE, if urgent { t.warn } else { t.fg });
                        middle += ROW;
                    }
                    for line in tip {
                        left(&mut canvas, PAD, middle, &line, LABEL, t.muted);
                        middle += ROW;
                    }
                }
                Block::Meter { label, value, fraction, warn } => {
                    let bar = Rect::new(r.x + 96.0, y - 3.0, r.width - 96.0 - 66.0, 6.0);
                    if let Some(f) = fraction.filter(|f| f.is_finite()) {
                        widgets::meter(&mut canvas, t, bar, f.clamp(0.0, 1.0), warn);
                    }
                    let colour = if warn { t.warn } else { t.fg };
                    right(&mut canvas, r.right(), y, &fit(&value, VALUE, 62.0), VALUE, colour);
                    left(&mut canvas, r.x, y, &fit(label, LABEL, bar.x - r.x - 8.0), LABEL, t.muted);
                }
                Block::Line { label, value, warn } => {
                    let end = left(&mut canvas, r.x, y, label, LABEL, t.muted);
                    let width = if label.is_empty() { r.width } else { r.right() - end - 10.0 };
                    let colour = if warn { t.warn } else { t.fg };
                    right(&mut canvas, r.right(), y, &fit(&value, VALUE, width), VALUE, colour);
                }
                Block::Memory(vram) => memory(&mut canvas, t, r, vram),
                Block::Divider => canvas.fill(r, t.line),
            }
        }
        canvas.outline(Rect::new(0.0, 0.0, self.size.width, self.size.height), 10.0, 1.0, t.line);
        canvas.finish(10.0)
    }
}

pub(super) fn left(c: &mut Canvas, x: f32, y: f32, text: &str, style: TextStyle, colour: Rgb) -> f32 {
    x + c.text(Point::new(x, baseline(y, style)), text, style, colour)
}

pub(super) fn right(c: &mut Canvas, x: f32, y: f32, text: &str, style: TextStyle, colour: Rgb) -> f32 {
    let start = x - measure(text, style);
    left(c, start, y, text, style, colour);
    start
}

/// Figures in columns of one width, all of one size and on one line; the first one's label in the accent.
fn figures(c: &mut Canvas, t: &Theme, r: Rect, cells: &[Cell]) {
    let column = r.width / cells.len().max(1) as f32;
    let widest = cells.iter().map(|cell| measure(&cell.value, FIGURE)).fold(1.0, f32::max);
    let mut style = FIGURE;
    style.size *= ((column - 8.0) / widest).min(1.0);
    for (i, cell) in cells.iter().enumerate() {
        let middle = r.x + column * (i as f32 + 0.5);
        left(c, middle - measure(&cell.value, style) / 2.0, r.y + 17.0, &cell.value, style, t.fg);
        let label = fit(cell.label, LABEL, column - 6.0);
        left(c, middle - measure(&label, LABEL) / 2.0, r.bottom() - 8.0, &label, LABEL, if cell.main { t.accent } else { t.muted });
    }
}

/// The compact panel: the rate, a cell for each figure and the frame times, on an accent line.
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
            left(c, start, r.y + 15.5, cell.label.trim_end(), CELL_LABEL, t.muted);
            left(c, start, r.y + 33.5, &cell.value, CELL, t.fg);
        }
        x = start + cell.width + CELL_GAP;
    }
    if !view.frames_ms.is_empty() {
        graph::spark(c, t, Rect::new(x, r.y, r.right() - x, r.height), view);
    }
    c.fill(Rect::new(r.x, r.bottom() - 3.0, r.width, 3.0), t.accent);
}

/// The rates in tiles of one width: what the screen shows (in the accent), what the game makes, and its time.
fn rate(c: &mut Canvas, t: &Theme, r: Rect, displayed: f32, real: Option<f32>, ms: Option<f32>) {
    let digits = |fps: f32| format!("{:.0}", fps.clamp(0.0, 9999.0));
    let mut tiles = vec![(digits(displayed), "FPS", true)];
    tiles.extend(real.map(|fps| (digits(fps), tr("real FPS"), false)));
    tiles.extend(ms.map(|ms| (format!("{:.1}", ms.clamp(0.0, 9999.0)), "ms", false)));
    let width = (r.width - TILE_GAP * (tiles.len() - 1) as f32) / tiles.len() as f32;
    let mut x = r.x;
    for (value, label, main) in tiles {
        let tile = Rect::new(x, r.y, width, r.height);
        c.surface(tile, 8.0, if main { t.panel.mix(t.accent, 0.16) } else { t.panel });
        c.outline(tile, 8.0, 1.0, if main { t.accent } else { t.line });
        let mut style = TextStyle::new(Face::Heading, if main { 32.0 } else { 22.0 });
        style.size *= ((width - 16.0) / measure(&value, style)).min(1.0);
        let middle = tile.x + width / 2.0;
        left(c, middle - measure(&value, style) / 2.0, tile.y + 23.0, &value, style, t.fg);
        let label = fit(label, LABEL, width - 12.0);
        left(c, middle - measure(&label, LABEL) / 2.0, tile.bottom() - 13.0, &label, LABEL, if main { t.accent } else { t.muted });
        x += width + TILE_GAP;
    }
}

pub(super) fn low(ms: f32) -> String {
    if ms.is_finite() && ms > 0.0 {
        format!("{:.0}", (1000.0 / ms).min(9999.0))
    } else {
        "-".to_owned()
    }
}

/// "2x"; one decimal only away from a whole multiplier.
pub(super) fn ratio(ratio: f32) -> String {
    let nearest = ratio.round();
    if (nearest - 0.15..=nearest + 0.15).contains(&ratio) { format!("{nearest:.0}x") } else { format!("{ratio:.1}x") }
}

/// The generator's name for the strip, whose labels live as long as the program.
pub(super) fn backend(name: &str) -> &'static str {
    ["XeSS", "FSR", "DLSS", "MVFG"].into_iter().find(|known| name.eq_ignore_ascii_case(known)).unwrap_or(tr("Frame gen"))
}

pub(super) fn badge(fg: &FrameGeneration) -> String {
    let backend = if fg.backend.is_empty() { tr("Frame gen") } else { &fg.backend };
    format!("{backend} {}", ratio(fg.ratio))
}

fn resolution(c: &mut Canvas, t: &Theme, r: Rect, render: Option<([u32; 2], [u32; 2])>, fg: Option<&FrameGeneration>) {
    let y = r.center().y;
    let mut end = r.right();
    if let Some(fg) = fg {
        let width = if render.is_some() { r.width * 0.4 } else { r.width };
        end = right(c, end, y, &fit(&badge(fg), VALUE, width), VALUE, t.fg) - 10.0;
    }
    if let Some(([w, h], [ow, oh])) = render {
        let from = fit(&format!("{w}×{h}"), VALUE, (end - r.x) * 0.5);
        let x = left(c, r.x, y, &from, VALUE, t.fg);
        let to = if crate::lang::chinese() { format!(" → {ow}×{oh}") } else { format!(" to {ow}×{oh}") };
        left(c, x, y, &fit(&to, LABEL, end - x), LABEL, t.muted);
    }
}

fn trio(c: &mut Canvas, t: &Theme, r: Rect, lows: Lows) {
    let labels = ["1% low", "0.1% low", "Longest, last minute"].map(tr);
    let figures = [low(lows.one_percent_ms), low(lows.tenth_percent_ms), format!("{:.1} ms", lows.longest_ms)];
    let widths = labels.map(|s| measure(s, LABEL));
    let gap = (r.width - widths.iter().sum::<f32>()) / 2.0;
    let style = TextStyle::new(Face::Heading, 16.0);
    let mut x = r.x;
    for ((label, value), width) in labels.into_iter().zip(figures).zip(widths) {
        left(c, x, r.y + ROW / 2.0, label, LABEL, t.muted);
        let value = fit(&value, style, (r.right() - x).min(width + gap - 4.0));
        left(c, x, r.bottom() - ROW / 2.0, &value, style, t.fg);
        x += width + gap;
    }
}

fn memory(c: &mut Canvas, t: &Theme, r: Rect, vram: &Vram) {
    let y = r.y + ROW / 2.0;
    left(c, r.x, y, tr("VRAM"), LABEL, t.muted);
    let target = vram.target.filter(|&n| n > 0).unwrap_or(vram.budget);
    let of = if target > 0 {
        crate::lang::pick(format!(" of {:.1} GB", gb(target)), || format!(" / {:.1} GB", gb(target)))
    } else {
        " GB".into()
    };
    let end = right(c, r.right(), y, &of, LABEL, t.muted);
    let colour = if target > 0 && vram.used > target { t.warn } else { t.fg };
    right(c, end, y, &format!("{:.1}", gb(vram.used)), VALUE, colour);

    let bar = Rect::new(r.x, r.y + ROW + 6.0, r.width, 8.0);
    widgets::vram_bar(c, t, bar, vram);
    let mut index = 0;
    let mut y = bar.bottom() + 8.0 + ROW / 2.0;
    for row in pool_rows(&vram.pools, r.width) {
        let column = if row.len() == 1 { r.width } else { (r.width - COLUMN_GAP) / 2.0 };
        let mut x = r.x;
        for pool in row {
            let colour = widgets::segment_colour(t, index, vram.pools.len());
            c.rounded(Rect::new(x, y - 4.0, 8.0, 8.0), 2.0, colour);
            let amount = fit(&format!("{:.1}", gb(pool.bytes)), VALUE, column * 0.5);
            let end = right(c, x + column, y, &amount, VALUE, t.fg);
            let label = fit(&pool.name, LABEL, end - x - POOL_LABEL_X - POOL_GAP);
            left(c, x + POOL_LABEL_X, y, &label, LABEL, t.muted);
            index += 1;
            x += column + COLUMN_GAP;
        }
        y += ROW + 1.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rates_of_any_length_stay_inside_their_tiles() {
        let theme = Theme::EMBER;
        for (real, ms) in [(None, None), (Some(312.0), None), (Some(9999.0), Some(9999.0))] {
            let mut canvas = Canvas::new(crate::Size::new(280.0, 58.0), 1.0, theme.bg);
            rate(&mut canvas, &theme, Rect::new(PAD, 0.0, 280.0 - 2.0 * PAD, 58.0), f32::MAX, real, ms);
            let picture = canvas.finish(0.0);
            for row in picture.pixels.chunks_exact(280) {
                assert!(row[..15].iter().chain(&row[265..]).all(|pixel| *pixel == theme.bg.0));
            }
            assert!(picture.pixels.contains(&theme.fg.0));
        }
    }

    #[test]
    fn generation_badge_snaps_near_whole_multipliers() {
        let badge_for = |backend: &str, ratio| badge(&FrameGeneration { backend: backend.into(), ratio, fps: 124.0 });
        for ratio in [1.85, 2.0, 2.15] {
            assert_eq!(badge_for("DLSS", ratio), "DLSS 2x");
        }
        assert_eq!(badge_for("FSR", 3.0), "FSR 3x");
        assert_eq!(badge_for("DLSS", 3.99), "DLSS 4x");
        assert_eq!(badge_for("XeSS", 1.6), "XeSS 1.6x");
        assert_eq!(badge_for("", 2.0), "Frame gen 2x");
    }
}
