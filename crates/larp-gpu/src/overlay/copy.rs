//! Upload each redraw once, then blend the same texture on every present.

use std::mem::MaybeUninit;
use std::sync::{Arc, Mutex, Weak};
use std::sync::atomic::{AtomicU8, Ordering};
use larp_overlay::Picture;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

use super::{PanelPosition, blend};
use super::fit::{Fit, Room};
use super::places::{Job, Place, PLACES};
use crate::host::{Host, transition};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Output {
    pub size: (u32, u32),
    /// What the panels are laid out for: `size` in the shape it is seen in ([`crate::host::seen_size`]).
    pub seen: (u32, u32),
    pub percent: u32,
    pub position: PanelPosition,
    pub opacity: u32,
}

impl Output {
    fn new(place: Place, size: (u32, u32)) -> Self {
        let (percent, position) = match place {
            Place::Corner => (super::panel_scale(), super::panel_position()),
            Place::Middle => (super::menu_scale(), PanelPosition::TopLeft),
            _ => (100, PanelPosition::TopLeft),
        };
        Self { size, seen: crate::host::seen_size(size), percent, position, opacity: super::overlay_opacity() }
    }
}

struct Buffer {
    upload: ID3D12Resource,
    mapped: usize,
    texture: ID3D12Resource,
    view: blend::View<'static>,
}

#[derive(Default)]
pub(super) struct Pool {
    size: (u32, u32),
    free: Vec<Buffer>,
}

impl Buffer {
    fn new(host: &Host, size: (u32, u32), bytes: usize) -> Option<Self> {
        let (upload, data) = host.upload_buffer(crate::hostmem::Pool::Upload, bytes as u64)?;
        let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Width: u64::from(size.0), Height: size.1, DepthOrArraySize: 1, MipLevels: 1,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            ..Default::default()
        };
        let mut texture = None;
        // SAFETY: a typed, single-sample texture. New and retired textures
        // have the same rest state, even if their first list was discarded.
        unsafe {
            host.device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc,
                D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE, None, &mut texture).ok()?;
        }
        let texture = texture?;
        crate::hostmem::committed(crate::hostmem::Pool::Textures, &heap, &texture);
        let view = blend::pass(&host.device)?.view(&host.device, &texture)?;
        Some(Self { upload, mapped: data as usize, texture, view })
    }
}

// A second recorder must never read a texture whose upload might still
// be cancelled. Both submitters use the same ordered graphics queue.
#[derive(Default)]
struct Upload(AtomicU8);

impl Upload {
    const FRESH: u8 = 0;
    const RECORDING: u8 = 1;
    const READY: u8 = 2;

    fn begin(&self) -> Option<bool> {
        match self.0.compare_exchange(Self::FRESH, Self::RECORDING, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => Some(true),
            Err(Self::READY) => Some(false),
            _ => None,
        }
    }

    fn finish(&self, submitted: bool) {
        self.0.store(if submitted { Self::READY } else { Self::FRESH }, Ordering::Release);
    }
}

/// Each present retains its own Arc until retirement. Only the last
/// reference may recycle the upload, texture and descriptor together.
pub(super) struct Prepared {
    buffer: Option<Buffer>,
    pool: Weak<Mutex<Pool>>,
    footprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT,
    upload: Upload,
    /// Where it is drawn, in the output's pixels.
    fit: Fit,
    /// Where it was laid out, and how large, in [`Output::seen`]'s pixels: what the notices make room for.
    laid: (Fit, u32, u32),
}

impl Drop for Prepared {
    fn drop(&mut self) {
        let Some(pool) = self.pool.upgrade() else { return };
        let f = self.footprint.Footprint;
        let mut pool = pool.lock().unwrap_or_else(|e| e.into_inner());
        if pool.size == (f.Width, f.Height) && pool.free.len() < 2 {
            pool.free.push(self.buffer.take().unwrap());
        }
    }
}

fn write(picture: &Picture, to: &mut [MaybeUninit<u8>], pitch: usize) {
    let width = picture.width as usize;
    let rows = picture.pixels.chunks_exact(width).zip(picture.alpha.chunks_exact(width));
    for ((rgb, alpha), out) in rows.zip(to.chunks_exact_mut(pitch)) {
        for ((&[r, g, b], &a), dst) in rgb.iter().zip(alpha).zip(out.as_chunks_mut::<4>().0) {
            *dst = [r, g, b, a].map(MaybeUninit::new);
        }
    }
}

/// Where `length` pixels from `start` of `from` are in `to`.
fn squeezed(start: u32, length: u32, from: u32, to: u32) -> (u32, u32) {
    if from == to || from == 0 {
        return (start, length);
    }
    let at = |v: u32| ((u64::from(v) * u64::from(to) + u64::from(from) / 2) / u64::from(from)) as u32;
    let begin = at(start);
    (begin, at(start + length).saturating_sub(begin).max(1))
}

/// For each of `to` pixels, the first of the `from` ones it covers and the share of each (sum 1).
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
    let size = (picture.width, picture.height);
    if picture.width + fit.x > output.size.0 || picture.height + fit.y > output.size.1 {
        return None;
    }
    let pitch = (picture.width as usize * 4).next_multiple_of(D3D12_TEXTURE_DATA_PITCH_ALIGNMENT as usize);
    let bytes = pitch * picture.height as usize;
    let spare = {
        let mut pool = pool.lock().unwrap_or_else(|e| e.into_inner());
        if pool.size != size {
            pool.size = size;
            pool.free.clear();
        }
        pool.free.pop()
    };
    let buffer = spare.or_else(|| Buffer::new(host, size, bytes))?;
    // SAFETY: the upload stays mapped. Only a new or fully retired buffer
    // can be here, with pitch bytes for each row.
    write(picture, unsafe { std::slice::from_raw_parts_mut(buffer.mapped as *mut _, bytes) }, pitch);
    let footprint = D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
        Offset: 0,
        Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
            Format: DXGI_FORMAT_R8G8B8A8_UNORM, Width: size.0, Height: size.1, Depth: 1, RowPitch: pitch as u32,
        },
    };
    Some(Arc::new(Prepared {
        buffer: Some(buffer), pool: Arc::downgrade(pool), footprint, upload: Upload::default(), fit, laid,
    }))
}

impl Prepared {
    fn intersects(&self, other: &Self) -> bool {
        let a = self.footprint.Footprint;
        let b = other.footprint.Footprint;
        self.fit.x < other.fit.x + b.Width && other.fit.x < self.fit.x + a.Width
            && self.fit.y < other.fit.y + b.Height && other.fit.y < self.fit.y + a.Height
    }

    fn copy(&self, list: &ID3D12GraphicsCommandList) {
        let buffer = self.buffer.as_ref().unwrap();
        let from = D3D12_TEXTURE_COPY_LOCATION {
            // SAFETY: borrowed pointers, retained by the present.
            pResource: unsafe { std::mem::transmute_copy(&buffer.upload) },
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: self.footprint },
        };
        let to = D3D12_TEXTURE_COPY_LOCATION {
            // SAFETY: as above.
            pResource: unsafe { std::mem::transmute_copy(&buffer.texture) },
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
        };
        let read = D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE;
        let write = D3D12_RESOURCE_STATE_COPY_DEST;
        // SAFETY: exclusive first upload, matching RGBA footprint and texture.
        unsafe {
            list.ResourceBarrier(&[transition(&buffer.texture, read, write)]);
            list.CopyTextureRegion(&to, 0, 0, 0, &from, None);
            list.ResourceBarrier(&[transition(&buffer.texture, write, read)]);
        }
    }
}

/// Frame generation can reject a list after recording, including on Close
/// failure. Dropping that batch without submitting makes the uploads retry.
#[derive(Default)]
pub(crate) struct Batch {
    panels: Vec<(Arc<Prepared>, bool)>,
    menu: Option<Arc<Job>>,
}

impl Batch {
    pub(crate) fn submitted(mut self) -> Self {
        for (panel, first) in &mut self.panels {
            if std::mem::take(first) {
                panel.upload.finish(true);
            }
        }
        if let Some(menu) = self.menu.take() {
            menu.presented();
        }
        self
    }
}

impl Drop for Batch {
    fn drop(&mut self) {
        for (panel, first) in &self.panels {
            if *first {
                panel.upload.finish(false);
            }
        }
    }
}

/// A panel to draw on this present, where it was fitted.
struct Chosen {
    place: Place,
    panel: Arc<Prepared>,
    job: Arc<Job>,
}

/// The panels to draw over a `width` x `height` output, in order. Each
/// small notice fits around the panels before it.
fn choose(host: &Host, width: u32, height: u32) -> Vec<Chosen> {
    let mut chosen = Vec::new();
    let mut room = Room::default();
    let menu = super::menu_shown();
    // A scale change can leave the previous raster on screen until its
    // replacement is ready. Test against the exact panel we will draw last.
    let mut middle = if menu {
        Place::Middle.panel(host, Output::new(Place::Middle, (width, height)), room)
    } else {
        None
    };
    for place in PLACES {
        if menu && matches!(place, Place::Top | Place::Alert) {
            continue;
        }
        let output = Output::new(place, (width, height));
        let prepared = match place {
            Place::Middle => middle.take(),
            _ => place.panel(host, output, room),
        };
        let Some((panel, job)) = prepared else { continue };
        if place == Place::Corner && middle.as_ref().is_some_and(|(menu, _)| panel.intersects(menu)) {
            continue;
        }
        let (fit, w, h) = panel.laid;
        match place {
            Place::Corner => room.reserve(output.position, fit, w, h),
            Place::Top => room.top_bottom = fit.y + h,
            Place::Middle | Place::Alert | Place::Award => {}
        }
        chosen.push(Chosen { place, panel, job });
    }
    chosen
}

/// The reference white the panels are put at: an HDR10 output's paper
/// white, else none (display values, or scRGB's 1.0).
fn white(format: DXGI_FORMAT) -> f32 {
    if format == DXGI_FORMAT_R10G10B10A2_UNORM && crate::hdr::hdr_active() {
        crate::hdr::paper_white()
    } else {
        0.0
    }
}

fn supported(format: DXGI_FORMAT) -> bool {
    matches!(format, DXGI_FORMAT_R8G8B8A8_UNORM | DXGI_FORMAT_B8G8R8A8_UNORM
        | DXGI_FORMAT_R10G10B10A2_UNORM | DXGI_FORMAT_R16G16B16A16_FLOAT)
}

/// Back is a render target throughout. Keep the submitted batch until
/// the list retires. Unsupported targets or a refused PSO skip the overlay.
pub(crate) fn record(
    host: &Host, list: &ID3D12GraphicsCommandList, back: &ID3D12Resource,
    format: DXGI_FORMAT, width: u32, height: u32,
) -> Option<Batch> {
    if !supported(format) {
        return None;
    }
    let pass = blend::pass(&host.device)?;
    let pipeline = pass.pipeline(&host.device, format)?;
    let white = white(format);
    let mut batch = Batch::default();
    for Chosen { place, panel, job } in choose(host, width, height) {
        let Some(first) = panel.upload.begin() else { continue };
        if batch.panels.is_empty() {
            pass.begin(list, host.rtv(0, Some(back), None), &pipeline);
        }
        if first {
            panel.copy(list);
        }
        let f = panel.footprint.Footprint;
        panel.buffer.as_ref().unwrap().view.draw(list, panel.fit, (f.Width, f.Height), format, white);
        if place == Place::Middle {
            batch.menu = Some(job);
        }
        batch.panels.push((panel, first));
    }
    (!batch.panels.is_empty()).then_some(batch)
}

/// The panels for one output, chosen and drawn but not recorded: AMD's
/// frame generation swap chain blends the same snapshot over both the real
/// and the generated pictures in its present callback
/// (`crate::fsrfg::PresentUi`). Holding it keeps the textures alive.
#[derive(Clone)]
pub(crate) struct PreparedPanels {
    panels: Vec<(Arc<Prepared>, Option<Arc<Job>>)>,
    format: DXGI_FORMAT,
}

impl PartialEq for PreparedPanels {
    fn eq(&self, other: &Self) -> bool {
        self.format == other.format
            && self.panels.len() == other.panels.len()
            && self.panels.iter().zip(&other.panels).all(|((a, _), (b, _))| Arc::ptr_eq(a, b))
    }
}

/// Chooses and draws the panels shown over a `width` x `height` output of
/// `format`, without recording anything yet.
pub(crate) fn prepare_panels(host: &Host, format: DXGI_FORMAT, width: u32, height: u32) -> Option<PreparedPanels> {
    if !supported(format) {
        return None;
    }
    let panels: Vec<_> = choose(host, width, height).into_iter()
        .map(|c| (c.panel, (c.place == Place::Middle).then_some(c.job)))
        .collect();
    (!panels.is_empty()).then_some(PreparedPanels { panels, format })
}

impl PreparedPanels {
    /// Blends the panels over the render target `target` (the swap chain's
    /// picture, in the render-target state) on `list`, a list the swap
    /// chain submits: a panel's first upload is recorded on it too.
    pub(crate) fn record(&self, host: &Host, list: &ID3D12GraphicsCommandList, target: D3D12_CPU_DESCRIPTOR_HANDLE) {
        let Some(pass) = blend::pass(&host.device) else { return };
        let Some(pipeline) = pass.pipeline(&host.device, self.format) else { return };
        let white = white(self.format);
        let mut begun = false;
        for (panel, job) in &self.panels {
            let Some(first) = panel.upload.begin() else { continue };
            if !begun {
                pass.begin(list, target, &pipeline);
                begun = true;
            }
            if first {
                panel.copy(list);
                // The swap chain runs every list it hands its callback.
                panel.upload.finish(true);
            }
            let f = panel.footprint.Footprint;
            panel.buffer.as_ref().unwrap().view.draw(list, panel.fit, (f.Width, f.Height), self.format, white);
            if let Some(job) = job {
                job.clone().presented();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prepared(fit: Fit, width: u32, height: u32) -> Prepared {
        let mut footprint = D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default();
        footprint.Footprint.Width = width;
        footprint.Footprint.Height = height;
        Prepared { buffer: None, pool: Weak::new(), footprint, upload: Upload::default(), fit, laid: (fit, width, height) }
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

    #[test]
    fn only_overlapping_huds_hide_behind_settings() {
        use crate::overlay::fit;
        use larp_overlay::{PerfView, Size, settings::SIZE};
        let screen = (2560, 1440);
        let raster = |size: Size, fit: Fit| {
            prepared(fit, (size.width * fit.scale).round() as u32, (size.height * fit.scale).round() as u32)
        };
        let settings = |percent| raster(SIZE, fit::settings(screen, percent).unwrap());
        let large = settings(115);
        let small = settings(75);
        let mut view = PerfView { fps: Some(40.0), ..Default::default() };
        let compact = view.size();
        view.full = Some(Default::default());
        view.frames_ms = vec![25.0; 40];
        let full = view.size();
        for position in [PanelPosition::TopLeft, PanelPosition::TopRight,
                         PanelPosition::BottomLeft, PanelPosition::BottomRight] {
            let hud = |size, zoom| raster(size, fit::corner(screen, size, zoom, position).unwrap());
            assert!(hud(full, 100).intersects(&large));
            assert!(!hud(full, 100).intersects(&small));
            assert!(!hud(compact, 75).intersects(&large));
        }
        assert_eq!(PLACES.last(), Some(&Place::Middle));
    }

    #[test]
    fn touching_edges_leave_the_hud_visible_but_one_shared_pixel_hides_it() {
        let panel = |x, y| prepared(Fit { x, y, scale: 1.0, most: 1.0 }, 100, 60);
        let menu = panel(100, 60);
        for (x, y) in [(0, 60), (200, 60), (100, 0), (100, 120)] {
            assert!(!panel(x, y).intersects(&menu));
        }
        for (x, y) in [(1, 1), (199, 1), (1, 119), (199, 119), (100, 60)] {
            assert!(panel(x, y).intersects(&menu));
        }
    }

    #[test]
    fn discarded_lists_retry_and_submitted_textures_are_read_only() {
        let panel = Arc::new(prepared(Fit { x: 0, y: 0, scale: 1.0, most: 1.0 }, 1, 1));
        let record = || Batch {
            panels: vec![(panel.clone(), panel.upload.begin().unwrap())],
            menu: None,
        };
        let discarded = record();
        assert!(discarded.panels[0].1);
        assert_eq!(panel.upload.begin(), None);
        drop(discarded);
        let retry = record();
        assert!(retry.panels[0].1);
        let first = retry.submitted();
        let second = record();
        assert!(!second.panels[0].1);
        drop(second); // A later rejected list cannot undo the first upload.
        let third = record().submitted();
        drop(first);
        assert!(!third.panels[0].1);
        assert_eq!(panel.upload.begin(), Some(false));
    }

    #[test]
    fn upload_preserves_alpha_and_row_padding() {
        let picture = Picture { width: 1, height: 2, pixels: vec![[80, 63, 0], [255; 3]], alpha: vec![102, 255], corner: 0 };
        let mut data = [MaybeUninit::new(0xcc); 32];
        write(&picture, &mut data, 16);
        // SAFETY: padding was initialized too.
        let data = data.map(|b| unsafe { b.assume_init() });
        assert_eq!(&data[..4], &[80, 63, 0, 102]);
        assert_eq!(&data[4..16], &[0xcc; 12]);
        assert_eq!(&data[16..20], &[255; 4]);
    }

    #[test]
    fn settings_change_only_the_affected_outputs() {
        use crate::overlay::*;
        let snapshot = || PLACES.map(|p| Output::new(p, (1920, 1080)));
        let initial = snapshot();
        assert_eq!(initial[0].position, PanelPosition::TopLeft);
        assert_eq!(initial[4].percent, 100);
        assert_eq!(initial[0].opacity, 80);
        ask_panel_scale(500);
        assert_eq!(snapshot()[0].percent, 200);
        assert_eq!(&snapshot()[1..], &initial[1..]);
        ask_panel_scale(100);
        ask_panel_position(PanelPosition::BottomRight);
        assert_ne!(snapshot()[0], initial[0]);
        assert_eq!(&snapshot()[1..], &initial[1..]);
        ask_panel_position(PanelPosition::TopLeft);
        for percent in [0, 75, 115, 500, 100] {
            ask_menu_scale(percent);
            assert_eq!(snapshot()[4].percent, percent.clamp(75, 115));
            assert_eq!(&snapshot()[..4], &initial[..4]);
        }
        for percent in [0, 40, 100, 500, 80] {
            ask_overlay_opacity(percent);
            assert!(snapshot().iter().all(|o| o.opacity == percent.clamp(40, 100)));
        }
        assert_eq!(snapshot(), initial);
    }
}
