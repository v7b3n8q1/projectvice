// ProjectVice 0.1.0: the F10 menu with its pages across the top and the description on the left, and the F9 panel in tiles and bars
import fs from 'fs'
const D='crates/larp-overlay/src/'
const ed=(f,ps)=>{let s=fs.readFileSync(D+f,'utf8');const crlf=s.includes('\r\n');if(crlf)s=s.replace(/\r\n/g,'\n');for(const [a,b] of ps){if(s.split(a).length!==2)throw Error(f+' x'+(s.split(a).length-1)+': '+a.slice(0,90));s=s.replace(a,()=>b)}fs.writeFileSync(D+f,crlf?s.replace(/\n/g,'\r\n'):s)}
ed('settings/layout.rs',[
[`/// The tabs' column down the left side, and where the page beside it starts.
pub(super) const RAIL: Rect = Rect::new(0.0, 0.0, 196.0, SIZE.height);
pub(super) const EDGE: f32 = 26.0;
pub(super) const PAGE: f32 = RAIL.width + EDGE;`,`/// The bar across the top: the mark, the pages side by side, the frame rate.
pub(super) const HEAD: Rect = Rect::new(0.0, 0.0, SIZE.width, 64.0);
pub(super) const EDGE: f32 = 24.0;
/// Where the settings start, right of the cards.
pub(super) const PAGE: f32 = EDGE + CARD_WIDTH + 34.0;`],
[`pub(super) const LEAD: Rect = Rect::new(PAGE, 0.0, SIZE.width - PAGE - EDGE, 68.0);
const FOOT_HEIGHT: f32 = 48.0;
pub(super) const FOOT: Rect = Rect::new(RAIL.width, SIZE.height - FOOT_HEIGHT, SIZE.width - RAIL.width, FOOT_HEIGHT);
pub(super) const LOGO: Rect = Rect::new(18.0, 20.0, 34.0, 34.0);
const TAB_HEIGHT: f32 = 42.0;
const TAB_TOP: f32 = 84.0;
pub(super) const CLOSE: Rect = Rect::new(12.0, SIZE.height - 54.0, RAIL.width - 24.0, 40.0);
pub(super) const TAB: TextStyle = TextStyle::new(Face::SemiBold, 16.0);`,`pub(super) const LEAD: Rect = Rect::new(PAGE, HEAD.height, SIZE.width - PAGE - EDGE, 58.0);
const FOOT_HEIGHT: f32 = 50.0;
pub(super) const FOOT: Rect = Rect::new(0.0, SIZE.height - FOOT_HEIGHT, SIZE.width, FOOT_HEIGHT);
pub(super) const LOGO: Rect = Rect::new(EDGE, 16.0, 32.0, 32.0);
/// The pages start here and end before the frame rate.
const TABS_LEFT: f32 = 206.0;
const TABS_RIGHT: f32 = SIZE.width - EDGE - 92.0;
pub(super) const CLOSE: Rect = Rect::new(EDGE, FOOT.y + 9.0, 128.0, 32.0);
pub(super) const TAB: TextStyle = TextStyle::new(Face::SemiBold, 15.5);`],
[`    const GAP: f32 = 4.0;
    // Many tabs share the height above the close button.
    let room = (CLOSE.y - 40.0 - TAB_TOP) / view.tabs.len().max(1) as f32;
    let pitch = (TAB_HEIGHT + GAP).min(room);
    (0..view.tabs.len()).map(move |i| {
        (i, Rect::new(CLOSE.x, TAB_TOP + i as f32 * pitch, CLOSE.width, pitch - GAP))
    })
}

/// Where a tab's name starts.
pub(super) const TAB_INSET: f32 = 18.0;`,`    // Each as wide as its name; long ones share the room there is.
    let widths: Vec<f32> = view.tabs.iter().map(|s| (measure(s, TAB) + 2.0 * TAB_INSET).ceil()).collect();
    let squeeze = ((TABS_RIGHT - TABS_LEFT) / widths.iter().sum::<f32>().max(1.0)).min(1.0);
    let mut x = TABS_LEFT;
    widths.into_iter().enumerate().map(move |(i, width)| {
        let rect = Rect::new(x, 0.0, width * squeeze, HEAD.height);
        x = rect.right();
        (i, rect)
    })
}

/// The space either side of a tab's name.
pub(super) const TAB_INSET: f32 = 16.0;`],
[`const CARD_WIDTH: f32 = 296.0;
const SIDE: f32 = SIZE.width - EDGE - CARD_WIDTH;
const TOP: f32 = LEAD.y + LEAD.height;
pub(super) const VRAM: Rect = Rect::new(SIDE, TOP + 14.0, CARD_WIDTH, 68.0);`,`const CARD_WIDTH: f32 = 312.0;
const SIDE: f32 = EDGE;
const TOP: f32 = LEAD.y + LEAD.height;
pub(super) const VRAM: Rect = Rect::new(SIDE, HEAD.height + 18.0, CARD_WIDTH, 68.0);`],
[`pub(super) const LIST: Rect = Rect::new(LIST_X, TOP, SIDE - 22.0 - LIST_X, FOOT.y - TOP);`,`pub(super) const LIST: Rect = Rect::new(LIST_X, TOP, SIZE.width - EDGE + 4.0 - LIST_X, FOOT.y - TOP);`],
[`    if at.x < RAIL.right() {
        return`,`    if HEAD.contains(at) {
        return`],
[`    if at.x >= SIDE && view.info.reset`,`    if at.x < PAGE && view.info.reset`],
])
ed('settings/draw.rs',[
[`    rail(&mut canvas, theme, view);
    lead(`,`    head(&mut canvas, theme, view);
    lead(`],
[`/// The left column: the mark, the pages one under another, and the way out.
fn rail(c: &mut Canvas, t: &Theme, view: &SettingsView) {
    c.surface(RAIL, 0.0, t.panel);
    c.fill(Rect::new(RAIL.right() - 1.0, 0.0, 1.0, RAIL.height), t.line);
    widgets::logo(c, t, Point::new(LOGO.x, LOGO.y), LOGO.width);
    let brand = TextStyle::new(Face::Heading, 17.0);
    text(c, LOGO.right() + 11.0, LOGO.center().y, "ProjectVice", brand, t.fg);`,`/// The top bar: the mark, the pages side by side, and the frame rate.
fn head(c: &mut Canvas, t: &Theme, view: &SettingsView) {
    c.surface(HEAD, 0.0, t.panel);
    c.fill(Rect::new(0.0, HEAD.bottom() - 1.0, HEAD.width, 1.0), t.line);
    widgets::logo(c, t, Point::new(LOGO.x, LOGO.y), LOGO.width);
    let brand = TextStyle::new(Face::Heading, 17.0);
    text(c, LOGO.right() + 10.0, LOGO.center().y, "ProjectVice", brand, t.fg);`],
[`            c.rounded(rect, 8.0, t.panel.mix(t.accent, 0.2));
            c.rounded(Rect::new(rect.x, rect.y + 9.0, 3.0, rect.height - 18.0), 1.5, t.accent);
            t.fg
        } else if hover {
            c.rounded(rect, 8.0, t.surface);
            t.fg`,`            c.fill(Rect::new(rect.x, 0.0, rect.width, rect.height - 1.0), t.panel.mix(t.accent, 0.14));
            c.fill(Rect::new(rect.x, rect.bottom() - 3.0, rect.width, 3.0), t.accent);
            t.fg
        } else if hover {
            c.fill(Rect::new(rect.x, 0.0, rect.width, rect.height - 1.0), t.surface);
            t.fg`],
[`        let name = fit(&view.tabs[i], TAB, rect.width - TAB_INSET - 8.0);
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
}`,`        centred(c, rect.inset(6.0), &view.tabs[i], TAB, colour);
    }
    if let Some(fps) = view.fps.filter(|v| v.is_finite() && *v >= 0.0) {
        let unit = TextStyle::new(Face::Bold, 12.5);
        let number = TextStyle::new(Face::Bold, 27.0);
        let y = baseline(HEAD.center().y, number);
        let unit_x = HEAD.right() - EDGE - measure("FPS", unit);
        let digits = format!("{fps:.0}");
        c.text(Point::new(unit_x - 6.0 - measure(&digits, number), y), &digits, number, t.fg);
        c.text(Point::new(unit_x, y), "FPS", unit, t.accent);
    }
}`],
[`    let mut width = LEAD.width;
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
`,`    let width = LEAD.width;
`],
[`    c.fill(rule(LEAD.x, FOOT.y, LEAD.right()), t.line);
    let style = TextStyle::new(Face::SemiBold, 14.0);
    let y = FOOT.center().y;
    let left = LEAD.x;`,`    c.surface(FOOT, 0.0, t.panel);
    c.fill(rule(0.0, FOOT.y, FOOT.right()), t.line);
    let style = TextStyle::new(Face::SemiBold, 14.0);
    let y = FOOT.center().y;
    let hover = view.hover == Some(Target::Close);
    c.rounded(CLOSE, 7.0, if hover { t.hover } else { t.surface });
    text(c, CLOSE.x + 14.0, y, &fit(&super::labels().close, style, CLOSE.width - 68.0), style, if hover { t.fg } else { t.muted });
    widgets::key_cap(c, t, Point::new(CLOSE.right() - 44.0, y), "Esc");
    let version = TextStyle::new(Face::Regular, 12.5);
    let left = CLOSE.right() + 14.0 + text(c, CLOSE.right() + 14.0, y, &fit(&view.version, version, 130.0), version, t.subtle) + 18.0;`],
])
ed('settings/tests.rs',[
[`    let mut below = LOGO.bottom();
    for (i, rect) in tabs(&view) {
        assert!(rect.y >= below && rect.bottom() <= CLOSE.y && rect.right() < RAIL.right());
        assert!(measure(&view.tabs[i], TAB) <= rect.width - TAB_INSET - 8.0);
        assert_eq!(view.target(rect.center()), Some(Target::Tab(i)));
        below = rect.bottom();
    }`,`    let mut after = LOGO.right();
    for (i, rect) in tabs(&view) {
        assert!(rect.x >= after && rect.right() < SIZE.width - EDGE && rect.bottom() <= HEAD.bottom());
        assert!(measure(&view.tabs[i], TAB) <= rect.width - 2.0 * TAB_INSET + 0.5);
        assert_eq!(view.target(rect.center()), Some(Target::Tab(i)));
        after = rect.right();
    }`],
])
