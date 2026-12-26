// F9: a new look (one panel, three figures of one size, the frame times), the one of 0.1.0 as "classic", any place on the screen, more sizes. Run once.
import fs from 'fs'
const rd=f=>{const s=fs.readFileSync(f,'utf8');return[s.replace(/\r\n/g,'\n'),s.includes('\r\n')]},wr=(f,s,c)=>fs.writeFileSync(f,c?s.replace(/\n/g,'\r\n'):s)
const ed=(f,ps)=>{let[s,c]=rd(f);for(const[a,b,n=1]of ps){const k=s.split(a).length-1;if(k!==n)throw Error(f+' x'+k+': '+a.slice(0,100));s=s.split(a).join(b)}wr(f,s,c)}
const O='crates/larp-overlay/src/',G='crates/larp-gpu/src/',H='crates/larp-hle/src/settings'
// ---- the panel
ed(O+'perf.rs',[["    /// Everything else; `None` draws the compact panel.\n    pub full: Option<Box<Full>>,\n","    /// Everything else; `None` draws the compact panel.\n    pub full: Option<Box<Full>>,\n    /// The new look (`panel_style`): one panel, the rates as three figures of one size.\n    pub plain: bool,\n"]])
ed(O+'perf/layout.rs',[
["    Rate { displayed: f32, real: Option<f32>, ms: Option<f32> },\n","    Rate { displayed: f32, real: Option<f32>, ms: Option<f32> },\n    /// The new look: its name with the size and the generator beside it.\n    Heading(String),\n    /// The new look: figures of one size in columns of one width.\n    Figures(Vec<Cell>),\n    /// The new look: the frame times over the panel's whole width.\n    Spark(&'a PerfView),\n"],
["pub(super) const STRIP: f32 = 52.0;","/// The new look's figures: one size for all, so that they stand on one line.\npub(super) const FIGURE: TextStyle = TextStyle::new(Face::Heading, 34.0);\npub(super) const FIGURES: f32 = 50.0;\n\nfn figures(view: &PerfView) -> Vec<Cell> {\n    use crate::lang::tr;\n    let cell = |value: String, label: &'static str, main: bool| Cell { value, label, width: 0.0, main };\n    let whole = |v: f32| format!(\"{:.0}\", v.clamp(0.0, 9999.0));\n    let fg = view.frame_generation.as_ref();\n    let mut all = Vec::with_capacity(4);\n    if let Some(displayed) = fg.map(|f| f.fps).or(view.fps) {\n        all.push(cell(whole(displayed), \"FPS\", true));\n    }\n    if let Some(real) = fg.and(view.fps) {\n        all.push(cell(whole(real), tr(\"real FPS\"), false));\n    }\n    if let Some(ms) = view.frame_ms.filter(|ms| ms.is_finite()) {\n        all.push(cell(if ms < 9.95 { format!(\"{:.1}\", ms.max(0.0)) } else { whole(ms) }, \"ms\", false));\n    }\n    if let Some(lows) = view.lows.filter(|_| fg.is_none() && view.full.is_none()) {\n        all.push(cell(super::draw::low(lows.one_percent_ms), tr(\"1% low \").trim_end(), false));\n    }\n    all\n}\n\npub(super) const STRIP: f32 = 52.0;"],
["    pub fn new(view: &'a PerfView) -> Self {\n",`    /// The new look, short or with everything.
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
`],
["            Block::Graph(_) | Block::Limiter { .. } => 0.0,","            Block::Graph(_) | Block::Spark(_) | Block::Limiter { .. } => 0.0,"]])
ed(O+'perf/draw.rs',[
["use super::layout::{Block, ","use super::layout::{Block, FIGURE, "],
["                Block::Strip(cells, view) => strip(","                Block::Heading(text) => {\n                    widgets::logo(&mut canvas, t, Point::new(r.x, r.y), ROW);\n                    let end = left(&mut canvas, r.x + ROW + 8.0, y, \"ProjectVice\", TITLE, t.fg);\n                    right(&mut canvas, r.right(), y, &fit(&text, LABEL, r.right() - end - 12.0), LABEL, t.muted);\n                }\n                Block::Figures(cells) => figures(&mut canvas, t, r, &cells),\n                Block::Spark(view) => graph::spark(&mut canvas, t, r, view),\n                Block::Strip(cells, view) => strip("],
["fn badge(fg: &FrameGeneration)","pub(super) fn badge(fg: &FrameGeneration)"],
["/// The compact panel: the rate, a cell",`/// Figures in columns of one width, all of one size and on one line; the first one's label in the accent.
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

/// The compact panel: the rate, a cell`]])
{let[s,c]=rd(O+'perf.rs');const at=s.lastIndexOf('\n}');wr(O+'perf.rs',s.slice(0,at)+`

    #[test]
    fn the_new_look_has_three_even_figures_and_stays_whole() {
        let mut v = PerfView {
            plain: true, fps: Some(29.0), frame_ms: Some(34.1), frames_ms: vec![34.0; 120],
            render: Some(([1440, 1080], [1920, 1080])),
            lows: Some(Lows { one_percent_ms: 38.0, tenth_percent_ms: 41.0, longest_ms: 41.7 }),
            frame_generation: Some(FrameGeneration { backend: "XeSS".into(), ratio: 2.0, fps: 57.0 }),
            ..Default::default()
        };
        let shown = |v: &PerfView| Layout::new(v).blocks.iter().find_map(|(_, b)| match b {
            Block::Figures(cells) => Some(cells.iter().map(|c| c.value.clone()).collect::<Vec<_>>()),
            _ => None,
        });
        assert_eq!(shown(&v).unwrap(), ["57", "29", "34"]);
        assert_eq!(v.size(), Size::new(290.0, 120.0));
        check_size(&v, 1.0);
        v.fps = Some(9.0);
        assert_eq!(v.size(), Size::new(290.0, 120.0), "a changing figure moves nothing");
        v.frame_generation = None;
        assert_eq!(shown(&v).unwrap(), ["9", "34", "26"]);
        v.full = Some(Box::default());
        assert_eq!(v.size().width, 316.0);
        check_size(&v, 1.3);
        v.limiter = Some(Limiter { headline: "GPU is the limit".into(), figure: None, tip: None, urgent: false });
        check_size(&v, 0.8);
        let empty = PerfView { plain: true, ..Default::default() };
        check_size(&empty, 1.0);
    }
}
`,c)}
// ---- where, how large, which look
ed(G+'overlay.rs',[
["/// Resize the F9 panel on its next drawing, within 75% to 200%.","/// Resize the F9 panel on its next drawing, within 70% to 200%."],["percent.clamp(75, 200)","percent.clamp(70, 200)"],
["#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]\n#[repr(u32)]\npub enum PanelPosition {","#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]\npub enum PanelPosition {"],
["    BottomRight,\n}\n\nimpl PanelPosition {\n    pub fn from_index(index: u32) -> Self {\n        match index {\n            1 => Self::TopRight,\n            2 => Self::BottomLeft,\n            3 => Self::BottomRight,\n","    BottomRight,\n    /// Anywhere: the share of the free room left of it and above it, in percent.\n    Custom(u32, u32),\n}\n\nimpl PanelPosition {\n    pub fn from_index(index: u32) -> Self {\n        match index {\n            1 => Self::TopRight,\n            2 => Self::BottomLeft,\n            3 => Self::BottomRight,\n            4 => Self::Custom(PANEL_X.load(Ordering::Relaxed), PANEL_Y.load(Ordering::Relaxed)),\n"],
["static POSITION: AtomicU32 = AtomicU32::new(0);\n","static POSITION: AtomicU32 = AtomicU32::new(0);\nstatic PANEL_X: AtomicU32 = AtomicU32::new(0);\nstatic PANEL_Y: AtomicU32 = AtomicU32::new(0);\nstatic CLASSIC: AtomicU32 = AtomicU32::new(0);\n"],
["pub fn ask_panel_position(position: PanelPosition) {\n    POSITION.store(position as u32, Ordering::Relaxed);\n}","pub fn ask_panel_position(position: PanelPosition) {\n    let index = match position {\n        PanelPosition::TopLeft => 0,\n        PanelPosition::TopRight => 1,\n        PanelPosition::BottomLeft => 2,\n        PanelPosition::BottomRight => 3,\n        PanelPosition::Custom(x, y) => {\n            ask_panel_x(x);\n            ask_panel_y(y);\n            4\n        }\n    };\n    POSITION.store(index, Ordering::Relaxed);\n}\n\n/// [`PanelPosition::Custom`]'s place, in percent.\npub fn ask_panel_x(percent: u32) {\n    PANEL_X.store(percent.min(100), Ordering::Relaxed);\n}\n\npub fn ask_panel_y(percent: u32) {\n    PANEL_Y.store(percent.min(100), Ordering::Relaxed);\n}\n\n/// `panel_style`: the F9 panel of 0.1.0, or the new one.\npub fn ask_classic_panel(on: bool) {\n    CLASSIC.store(u32::from(on), Ordering::Relaxed);\n}\n\npub fn classic_panel() -> bool {\n    CLASSIC.load(Ordering::Relaxed) != 0\n}"]])
ed(G+'overlay/fit.rs',[
["    let requested = (HUD_SCALE * unit * percent as f32 / 100.0).max(MIN_TEXT_SCALE);","    // A size asked for under 100% goes under the smallest text too.\n    let requested = (HUD_SCALE * unit * percent as f32 / 100.0).max(MIN_TEXT_SCALE * percent.min(100) as f32 / 100.0);"],
["    let x = match position {\n        PanelPosition::TopLeft | PanelPosition::BottomLeft => inset,\n        _ => width - inset - (size.width * scale).round() as u32,\n    };\n    let y = match position {\n        PanelPosition::TopLeft | PanelPosition::TopRight => inset,\n        _ => height - inset - (size.height * scale).round() as u32,\n    };",
"    let free = |all: u32, panel: f32| (all - 2 * inset).saturating_sub((panel * scale).round() as u32);\n    let (free_x, free_y) = (free(width, size.width), free(height, size.height));\n    let x = inset + match position {\n        PanelPosition::TopLeft | PanelPosition::BottomLeft => 0,\n        PanelPosition::Custom(x, _) => (free_x * x.min(100) + 50) / 100,\n        _ => free_x,\n    };\n    let y = inset + match position {\n        PanelPosition::TopLeft | PanelPosition::TopRight => 0,\n        PanelPosition::Custom(_, y) => (free_y * y.min(100) + 50) / 100,\n        _ => free_y,\n    };"],
["            PanelPosition::BottomLeft | PanelPosition::BottomRight => return,","            // The notices stand at the top: only a panel in the upper half is in their way.\n            PanelPosition::Custom(x, y) if y < 50 => {\n                if x < 50 { self.corner_right = fit.x + width } else { self.corner_left = Some(fit.x) }\n            }\n            _ => return,"],
["corner((1280, 720), compact, 75, PanelPosition::TopLeft).unwrap().scale * 13.5 >= 11.0","corner((1280, 720), compact, 75, PanelPosition::TopLeft).unwrap().scale * 13.5 >= 8.2"],
["    #[test]\n    fn all_corners_inset_and","    #[test]\n    fn any_place_keeps_the_panel_on_the_screen() {\n        let size = Size::new(290.0, 120.0);\n        for output in [(1280, 720), (1920, 1080), (3440, 1440)] {\n            for percent in [70, 100, 200] {\n                let at = |p| corner(output, size, percent, p).unwrap();\n                assert_eq!(at(PanelPosition::Custom(0, 0)), at(PanelPosition::TopLeft));\n                assert_eq!(at(PanelPosition::Custom(100, 0)), at(PanelPosition::TopRight));\n                assert_eq!(at(PanelPosition::Custom(100, 100)), at(PanelPosition::BottomRight));\n                let middle = at(PanelPosition::Custom(50, 50));\n                let w = (size.width * middle.scale).round() as u32;\n                assert!((middle.x + w / 2).abs_diff(output.0 / 2) <= 2);\n            }\n        }\n    }\n\n    #[test]\n    fn all_corners_inset_and"]])
{let[s,c]=rd(G+'overlay/perf.rs');const m=/( +)PerfView \{\n/.exec(s);if(!m)throw 1;s=s.replace(m[0],m[0]+m[1]+'    plain: !super::super::classic_panel(),\n');wr(G+'overlay/perf.rs',s,c)}
// ---- the settings
const pc=(a,b,st)=>{const r=[];for(let i=a;i<=b;i+=st)r.push(i);return r}
const line=r=>{const o=[];for(let i=0;i<r.length;i+=18)o.push('            '+r.slice(i,i+18).join(', '));return o.join(',\n')}
ed('crates/larp-game/src/settings.rs',[['const PANEL_SCALES: &[Choice] = &[c("75%", 0.75), c("100%", 1.0), c("125%", 1.25), c("150%", 1.50), c("200%", 2.0)];','const PANEL_SCALES: &[Choice] = &[\n'+pc(70,200,5).map(n=>`    c("${n}%", ${(n/100).toFixed(2)}),`).join('\n')+'\n];']])
const extra=(q)=>`    ${q}Setting {
        key: "panel_style",
        page: Page::Picture,
        label: "Performance overlay style",
        about: "New: three even figures and the frame times. Classic: the overlay of ProjectVice 0.1.0.",
        target: ${q}Target::PanelScale,
        choices: &[
            ${q}Choice { text: "new", value: 0.0 },
            ${q}Choice { text: "classic", value: 1.0 },
        ],
        when: ${q}When::Now,
        env: Some("LARP_PANEL_STYLE"),
    },
`+['x','y'].map(a=>`    ${q}Setting {
        key: "panel_${a}",
        page: Page::Picture,
        label: "Performance overlay, ${a==='x'?'left to right':'top to bottom'}",
        about: "Where F9 stands when its position is Custom.",
        target: ${q}Target::PanelScale,
        choices: percentages!(
${line(pc(0,100,1))}
        ),
        when: ${q}When::Now,
        env: Some("LARP_PANEL_${a.toUpperCase()}"),
    },
`).join('')
ed(H+'/panels.rs',[
...['TopLeft','TopRight','BottomLeft','BottomRight'].map((n,i)=>[`PanelPosition::${n} as u32 as f64`,i+'.0']),
['            Choice { text: "bottom-right", value: 3.0 },\n','            Choice { text: "bottom-right", value: 3.0 },\n            Choice { text: "custom", value: 4.0 },\n'],
['"Choose which corner of the screen shows F9."','"Choose where on the screen F9 stands."'],
['        env: Some("LARP_PANEL_POSITION"),\n    },\n','        env: Some("LARP_PANEL_POSITION"),\n    },\n'+extra('')],
['        "overlay_opacity" => overlay::ask_overlay_opacity(percent),','        "panel_x" => overlay::ask_panel_x(percent),\n        "panel_y" => overlay::ask_panel_y(percent),\n        "panel_style" => overlay::ask_classic_panel(value != 0.0),\n        "overlay_opacity" => overlay::ask_overlay_opacity(percent),'],
['            if def.key == "panel_position" {','            if matches!(def.key, "panel_position" | "panel_style" | "panel_x" | "panel_y") {']])
ed(H+'.rs',[['        "panel_position" => Some("top-left"),','        "panel_position" => Some("top-left"),\n        "panel_style" => Some("new"),\n        "panel_x" | "panel_y" => Some("0%"),'],
['            "panel_position" => s.choices','            "panel_position" | "panel_style" => s.choices'],['            "menu_scale" => panels::parse_percent_env(&text, 75, 115),','            "panel_x" | "panel_y" => panels::parse_percent_env(&text, 0, 100),\n            "menu_scale" => panels::parse_percent_env(&text, 75, 115),'],['panels::parse_percent_env(&text, 75, 200)','panels::parse_percent_env(&text, 70, 200)']])
ed(H+'/menu/catalog.rs',[['&["panel_scale", "panel_position", "menu_scale"','&["panel_style", "panel_scale", "panel_position", "panel_x", "panel_y", "menu_scale"'],
['"Choose which corner of the screen shows F9."','"Choose where on the screen F9 stands. The launcher has a preview to drag it on."'],
['        "menu_scale" => ("Settings menu size"','        "panel_style" => ("Performance overlay style", "New shows three even figures and the frame times. Classic is the overlay of 0.1.0."),\n        "panel_x" => ("Overlay, left to right", "Where F9 stands when its position is Custom."),\n        "panel_y" => ("Overlay, top to bottom", "Where F9 stands when its position is Custom."),\n        "menu_scale" => ("Settings menu size"'],
['            ("panel_position", "bottom-right") => "右下".into(),','            ("panel_position", "bottom-right") => "右下".into(),\n            ("panel_position", "custom") => "自定义".into(),\n            ("panel_style", "new") => "新版".into(),\n            ("panel_style", "classic") => "经典".into(),'],
['        ("panel_position", "bottom-right") => "Bottom right",','        ("panel_position", "bottom-right") => "Bottom right",\n        ("panel_position", "custom") => "Custom",\n        ("panel_style", "new") => "New",\n        ("panel_style", "classic") => "Classic",'],
['    "panel_scale", "menu_scale", "overlay_opacity", "scaling_mode",','    "panel_scale", "panel_x", "panel_y", "menu_scale", "overlay_opacity", "scaling_mode",'],
['["Top left", "Top right", "Bottom left", "Bottom right"]','["Top left", "Top right", "Bottom left", "Bottom right", "Custom"]']])
ed(H+'/zh.rs',[['        "panel_position" => ("性能浮层位置", "F9 性能浮层显示在屏幕的哪个角落。"),','        "panel_position" => ("性能浮层位置", "F9 性能浮层显示在屏幕的什么位置。"),\n        "panel_style" => ("性能浮层样式", "新版：三个大小一致的数字与帧时间。经典：ProjectVice 0.1.0 的浮层。"),\n        "panel_x" => ("浮层左右位置", "位置设为自定义时 F9 的左右位置。"),\n        "panel_y" => ("浮层上下位置", "位置设为自定义时 F9 的上下位置。"),']])
// the launcher's copy
ed('launcher/src-tauri/src/settings.rs',[['            title::Choice {\n                text: "bottom-right",\n                value: 3.0,\n            },\n','            title::Choice {\n                text: "bottom-right",\n                value: 3.0,\n            },\n            title::Choice {\n                text: "custom",\n                value: 4.0,\n            },\n'],
['"Choose which corner of the screen shows F9."','"Choose where on the screen F9 stands."'],
['        env: Some("LARP_PANEL_POSITION"),\n    },\n','        env: Some("LARP_PANEL_POSITION"),\n    },\n'+extra('title::')],
['        "panel_position" => Some("top-left"),','        "panel_position" => Some("top-left"),\n        "panel_style" => Some("new"),\n        "panel_x" | "panel_y" => Some("0%"),']])
console.log('ok')
