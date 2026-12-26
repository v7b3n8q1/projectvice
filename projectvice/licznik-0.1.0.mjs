// ProjectVice 0.1.0: the F9 panel, whole: rates in tiles, meters as one bar a row, the graph under them
import fs from 'fs'
const D='crates/larp-overlay/src/'
const ed=(f,ps)=>{let s=fs.readFileSync(D+f,'utf8');const crlf=s.includes('\r\n');if(crlf)s=s.replace(/\r\n/g,'\n');for(const [a,b] of ps){if(s.split(a).length!==2)throw Error(f+' x'+(s.split(a).length-1)+': '+a.slice(0,90));s=s.replace(a,()=>b)}fs.writeFileSync(D+f,crlf?s.replace(/\n/g,'\r\n'):s)}
ed('perf/layout.rs',[
[`/// A meter's tile, two to a row.
pub(super) const TILE: f32 = 46.0;
const TILE_GAP: f32 = 8.0;`,`/// A meter: its name, a bar and the figure on one row.
pub(super) const METER: f32 = 24.0;
/// The tiles of the rates.
pub(super) const TILE: f32 = 58.0;
pub(super) const TILE_GAP: f32 = 8.0;`],
[`    Rate { displayed: f32, real: Option<f32> },`,`    Rate { displayed: f32, real: Option<f32>, ms: Option<f32> },`],
[`            layout.push(8.0, 40.0, Block::Rate { displayed, real: fg.and(view.fps) });`,`            let ms = view.frame_ms.filter(|ms| ms.is_finite());
            layout.push(12.0, TILE, Block::Rate { displayed, real: fg.and(view.fps), ms });`],
[`        if !view.frames_ms.is_empty() {
            layout.push(10.0, CAPTION + 80.0, Block::Graph(view));
        }
        if let Some(lows) = view.lows {
            layout.push(9.0, ROW * 2.0, Block::Lows(lows));
        }
        if let Some(limit) = &view.limiter {
            layout.limiter(limit, false, 10.0);
        }
        layout.resources(full);
        if let Some(warp) = &full.frame_warp {
            layout.warp(warp);
        }
`,`        layout.resources(full);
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
`],
[`        let width = (self.size.width - 2.0 * PAD - TILE_GAP) / 2.0;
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
        }
    }`,`        let gap = if matches!(self.blocks.last(), Some((_, Block::Meter { .. }))) { 0.0 } else { 10.0 };
        self.push(gap, METER, Block::Meter { label, value, fraction, warn });
    }`],
])
ed('perf/draw.rs',[
[`use super::layout::{Block, CELL,`,`use super::layout::{Block, TILE_GAP, CELL,`],
[`                Block::Rate { displayed, real } => rate(&mut canvas, t, r, displayed, real),`,`                Block::Rate { displayed, real, ms } => rate(&mut canvas, t, r, displayed, real, ms),`],
[`                    canvas.surface(r, 7.0, t.panel);
                    canvas.outline(r, 7.0, 1.0, if warn { t.warn } else { t.line });
                    let bar = Rect::new(r.x + 11.0, r.bottom() - 13.0, r.width - 22.0, 5.0);
                    let y = r.y + 16.0;
                    if let Some(f) = fraction.filter(|f| f.is_finite()) {
                        widgets::meter(&mut canvas, t, bar, f.clamp(0.0, 1.0), false);
                    }
                    let value = fit(&value, VALUE, 62.0);
                    let colour = if warn { t.warn } else { t.fg };
                    let end = right(&mut canvas, bar.right(), y, &value, VALUE, colour);
                    left(&mut canvas, bar.x, y, &fit(label, LABEL, end - bar.x - 6.0), LABEL, t.muted);`,`                    let bar = Rect::new(r.x + 96.0, y - 3.0, r.width - 96.0 - 66.0, 6.0);
                    if let Some(f) = fraction.filter(|f| f.is_finite()) {
                        widgets::meter(&mut canvas, t, bar, f.clamp(0.0, 1.0), warn);
                    }
                    let colour = if warn { t.warn } else { t.fg };
                    right(&mut canvas, r.right(), y, &fit(&value, VALUE, 62.0), VALUE, colour);
                    left(&mut canvas, r.x, y, &fit(label, LABEL, bar.x - r.x - 8.0), LABEL, t.muted);`],
[`/// The compact panel: an accent edge, the rate, then a cell for each figure and the frame times.`,`/// The compact panel: the rate, a cell for each figure and the frame times, on an accent line.`],
[`            left(c, start, r.y + 18.5, &cell.value, CELL, t.fg);
            left(c, start, r.y + 36.5, cell.label.trim_end(), CELL_LABEL, t.muted);`,`            left(c, start, r.y + 15.5, cell.label.trim_end(), CELL_LABEL, t.muted);
            left(c, start, r.y + 33.5, &cell.value, CELL, t.fg);`],
[`    c.fill(Rect::new(r.x, r.y, 4.0, r.height), t.accent);
}`,`    c.fill(Rect::new(r.x, r.bottom() - 3.0, r.width, 3.0), t.accent);
}`],
])
{const f=D+'perf/draw.rs';let s=fs.readFileSync(f,'utf8');const crlf=s.includes('\r\n');if(crlf)s=s.replace(/\r\n/g,'\n');const i=s.indexOf('fn rate('),j=s.indexOf('pub(super) fn low(');if(i<0||j<i)throw 1
s=s.slice(0,i)+`/// The rates in tiles of one width: what the screen shows (in the accent), what the game makes, and its time.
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

`+s.slice(j)
const k=s.indexOf('    #[test]\n    fn four_digit_rate_keeps'),m=s.indexOf('    #[test]\n    fn generation_badge_snaps');if(k<0||m<k)throw 2
s=s.slice(0,k)+`    #[test]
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

`+s.slice(m);fs.writeFileSync(f,crlf?s.replace(/\n/g,'\r\n'):s)}
ed('perf.rs',[
[`    fn meters_stand_two_to_a_row_and_never_overlap() {`,`    fn meters_stand_one_to_a_row_and_never_overlap() {`],
[`            for pair in tiles.chunks(2) {
                assert!(pair[0].width > 0.0 && pair[0].right() <= layout.size.width);
                if let [a, b] = pair {
                    assert_eq!((a.y, a.height, a.width), (b.y, b.height, b.width));
                    assert!(b.x > a.right() && b.right() <= layout.size.width);
                }
            }
            for rows in tiles.chunks(2).collect::<Vec<_>>().windows(2) {
                assert!(rows[1][0].y > rows[0][0].bottom());
            }`,`            for pair in tiles.windows(2) {
                assert_eq!((pair[0].x, pair[0].width), (pair[1].x, pair[1].width));
                assert!(pair[1].y >= pair[0].bottom() && pair[1].right() <= layout.size.width);
            }`],
[`            (_, Block::Header(_)), (_, Block::Rate { displayed: 1248.0, real: Some(312.0) }),
            (_, Block::Resolution(None, Some(_))), (_, Block::Graph(_)), ..
        ]));`,`            (_, Block::Header(_)), (_, Block::Rate { displayed: 1248.0, real: Some(312.0), ms: Some(3.2) }),
            (_, Block::Resolution(None, Some(_))), (_, Block::Meter { .. }), (_, Block::Graph(_)), ..
        ]));`],
])
