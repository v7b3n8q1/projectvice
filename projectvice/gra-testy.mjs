// The in-game panels' own tests, moved to the new layout. Run once, after gra.mjs.
import { readFileSync, writeFileSync } from 'node:fs'
const O = process.argv[2] + '/crates/larp-overlay/src/'
const once = (f, pairs) => { let t = readFileSync(O + f, 'utf8').replaceAll('\r\n', '\n'); for (const [a, b] of pairs) { const n = t.split(a).length - 1; if (n !== 1) throw new Error(`${f}: ${n} places for: ${a.slice(0, 90)}`); t = t.replace(a, () => b) } writeFileSync(O + f, t) }
{ let t = readFileSync(O + 'perf.rs', 'utf8').replaceAll('\r\n', '\n')
  const a = t.indexOf('        assert_eq!(v.size(), Size::new(280.0, 119.0));\n        check_size(&v, 1.23);'), b = t.indexOf('        v.limiter = Some(Limiter {', a); if (a < 0 || b < 0) throw new Error('sizes')
  t = t.slice(0, a) + `        let plain = v.size();
        assert_eq!(plain.height, 52.0);
        check_size(&v, 1.23);
        v.fps = Some(9.0);
        v.frame_ms = Some(9.9);
        assert_eq!(v.size(), plain, "a changing figure moves nothing");
        v.frame_generation = Some(FrameGeneration { backend: "DLSS".into(), ratio: 2.0, fps: 124.0 });
        assert_eq!(v.size().height, plain.height);
        assert!(v.size().width > plain.width);
` + t.slice(b)
  t = t.replace('        assert!(v.size().height > 119.0);\n', '        assert!(v.size().height > plain.height);\n').replace('        assert_eq!(sparse.size.width, 316.0);\n', '        assert_eq!(sparse.size.width, 330.0);\n')
  const c = t.indexOf('    #[test]\n    fn compact_graph_ends_at_the_corners'), d = t.indexOf('    #[test]\n    fn extremes_and_long_text_render', c); if (c < 0 || d < 0) throw new Error('compact')
  t = t.slice(0, c) + `    #[test]
    fn the_strip_ends_with_the_graph_and_the_warning_goes_under_it() {
        let mut v = PerfView {
            fps: Some(62.0), frame_ms: Some(16.1), render: Some(([1280, 720], [1920, 1080])),
            ..Default::default()
        };
        let without_graph = v.size().width;
        for n in [1, 120] {
            v.frames_ms = vec![16.1; n];
            for ratio in [1.0, 2.0, 3.0, 4.0] {
                v.frame_generation = (ratio > 1.0).then(|| FrameGeneration {
                    backend: "DLSS".into(), ratio, fps: 62.0 * ratio,
                });
                let layout = Layout::new(&v);
                let [(r, Block::Strip(cells, _))] = layout.blocks.as_slice() else { panic!() };
                assert_eq!((r.x, r.y, r.width, r.height), (0.0, 0.0, layout.size.width, 52.0));
                assert_eq!(cells.len(), if ratio > 1.0 { 4 } else { 2 });
                assert!(cells[0].main && cells[0].value == format!("{:.0}", 62.0 * ratio));
                let used: f32 = cells.iter().map(|c| c.width + 30.0).sum();
                assert_eq!(r.width, used + 128.0 + 4.0);
                check_size(&v, 1.17);
            }
        }
        v.frame_generation = None;
        assert_eq!(v.size().width, without_graph + 128.0);
        v.limiter = Some(Limiter {
            headline: "VRAM nearly full".into(), figure: None, tip: None, urgent: true,
        });
        let layout = Layout::new(&v);
        let [(strip, Block::Strip(..)), (warning, Block::Limiter { .. })] = layout.blocks.as_slice() else { panic!() };
        assert_eq!(strip.bottom(), warning.y);
        assert_eq!(warning.bottom(), layout.size.height);
    }

    #[test]
    fn meters_stand_two_to_a_row_and_never_overlap() {
        let mut v = PerfView { fps: Some(30.0), full: Some(Box::default()), ..Default::default() };
        let full = v.full.as_mut().unwrap();
        full.ram_total = 16 << 30;
        for (gpu, thread, expected) in [(None, None, 2), (Some(97.0), None, 3), (Some(97.0), Some(71.0), 4)] {
            let full = v.full.as_mut().unwrap();
            full.gpu_percent = gpu;
            full.cpu = Some(Cpu { own: 46.0, pc: 50.0, busiest_thread: thread });
            let layout = Layout::new(&v);
            let tiles: Vec<_> = layout.blocks.iter().filter(|(_, b)| matches!(b, Block::Meter { .. })).map(|(r, _)| *r).collect();
            assert_eq!(tiles.len(), expected);
            for pair in tiles.chunks(2) {
                assert!(pair[0].width > 0.0 && pair[0].right() <= layout.size.width);
                if let [a, b] = pair {
                    assert_eq!((a.y, a.height, a.width), (b.y, b.height, b.width));
                    assert!(b.x > a.right() && b.right() <= layout.size.width);
                }
            }
            for rows in tiles.chunks(2).collect::<Vec<_>>().windows(2) {
                assert!(rows[1][0].y > rows[0][0].bottom());
            }
            let last = tiles.last().unwrap().bottom();
            let after = layout.blocks.iter().position(|(_, b)| matches!(b, Block::Divider)).unwrap();
            assert!(layout.blocks[after].0.y > last);
        }
    }

    #[test]
    fn generation_keeps_the_badge_and_real_rate() {
        let mut v = PerfView {
            fps: Some(312.0), frame_ms: Some(3.2), frames_ms: vec![3.2; 120],
            frame_generation: Some(FrameGeneration { backend: String::new(), ratio: 4.0, fps: 1248.0 }),
            ..Default::default()
        };
        let layout = Layout::new(&v);
        let [(_, Block::Strip(cells, _))] = layout.blocks.as_slice() else { panic!() };
        let shown: Vec<_> = cells.iter().map(|c| (c.value.as_str(), c.label)).collect();
        assert_eq!(shown, [("1248", "FPS"), ("312", "real FPS"), ("4x", "Frame gen"), ("3.2", "ms")]);
        check_size(&v, 11.0 / 13.5);
        v.full = Some(Box::default());
        let full = Layout::new(&v);
        assert!(matches!(full.blocks.as_slice(), [
            (_, Block::Header(_)), (_, Block::Rate { displayed: 1248.0, real: Some(312.0) }),
            (_, Block::Resolution(None, Some(_))), (_, Block::Graph(_)), ..
        ]));
    }

` + t.slice(d); writeFileSync(O + 'perf.rs', t) }
once('perf/graph.rs', [
  ['        for axis in [0, AXIS as usize] {\n            let picture = view.draw(&Theme::EMBER, 1.0);\n            let width = picture.width as usize;\n', '        for full in [false, true] {\n            view.full = full.then(Box::default);\n            let picture = view.draw(&Theme::EMBER, 1.0);\n            let width = picture.width as usize;\n            // The strip has only the graph here, beside its accent edge.\n            let axis = if full { AXIS as usize } else { 4 };\n'],
  ['            }\n            view.full = Some(Box::default());\n        }\n', '            }\n        }\n'],
  ['        let rect = Rect::new(0.0, 0.0, 281.0, CAPTION + 100.0);\n', '        let rect = Rect::new(0.0, 0.0, 281.0, CAPTION + 100.0);\n        let area = Rect::new(0.0, CAPTION, 281.0, 100.0);\n'],
  ['        draw(&mut canvas, theme, rect, &view);\n', '        canvas.surface(rect, 0.0, theme.panel);\n        plot(&mut canvas, theme, area, &view, false);\n'],
])
once('perf/layout.rs', [['        let width = 316.0 - 2.0 * PAD;', '        let width = 330.0 - 2.0 * PAD;']])
