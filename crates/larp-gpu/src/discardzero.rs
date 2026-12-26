//! Discarded textures given zeroes, as the console gives them.
//!
//! The title takes a texture of its alias pool into use by a texture barrier with
//! `D3D12_TEXTURE_BARRIER_FLAG_DISCARD`. On the console that zeroes the texture, and the title
//! reads some before it writes them. D3D12 leaves what the memory held: with the pool's members
//! over each other as the title has them (`crate::poolheap`, "Tiled") that is another pass's
//! picture, and on an RX 6600 the indirect light took it in and blew out to white.
//!
//! So a discarding entry of a colour texture leads to the layout a clear needs, the range is
//! cleared to zero, and a second barrier leads on to the layout the title asked for. A target is
//! cleared through a target view; another texture through an unordered access view, for which the
//! list gets a descriptor heap of ours (its own state is set again before its next draw or
//! dispatch, `HostList::pass_state_left`). Depth textures and those with neither use are left.
//!
//! Most of them the title writes whole before it reads them, and zeroing those is work for
//! nothing: `discard_classes.txt` lists the kinds of texture found so, by format, size against the
//! render and output sizes, and use. A kind it does not list, and every kind before those sizes
//! are known, is zeroed.
//!
//! That the console zeroes was read in PengVIn (GPL-3.0, `dev.discard_zero`), and the list is
//! its own (`crates/pengvin-vk/src/d3d12x/discard_classes.txt`, 0.3.2); the code is ours.
//!
//! `LARP_DISCARD_ZERO`: unset, on where an AMD card has the pool in tiles; `1` always, `0` never;
//! `all`, always and without the list.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT;

use crate::barriers::Texture;
use crate::host::HostList;
use crate::resource::HostTexture;

const TARGET: u32 = 0x1;
const DEPTH: u32 = 0x2;
const UNORDERED: u32 = 0x4;

/// The pool was laid out in tiles on an AMD card ([`wanted_by_pool`]).
static POOL: AtomicBool = AtomicBool::new(false);

/// The alias pool's members lie over each other as the title's pages do.
pub(crate) fn wanted_by_pool() {
    POOL.store(true, Relaxed);
}

pub(crate) fn on() -> bool {
    static ASKED: OnceLock<Option<bool>> = OnceLock::new();
    let asked = *ASKED.get_or_init(|| match std::env::var("LARP_DISCARD_ZERO").ok().as_deref().map(str::trim) {
        Some("1" | "all") => Some(true),
        Some("0") => Some(false),
        _ => None,
    });
    asked.unwrap_or_else(|| POOL.load(Relaxed))
}

/// A kind of texture as the list names them: format, width, height, depth, mips, layers, and the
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
        let c: Vec<&str> = row.split('\t').collect();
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

/// How a texture with `flags` is cleared on a list: as a target, by unordered access, or not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum How {
    Target,
    Unordered,
}

fn how(flags: u32, compute: bool) -> Option<How> {
    if flags & DEPTH != 0 {
        None
    } else if flags & TARGET != 0 && !compute {
        Some(How::Target)
    } else if flags & UNORDERED != 0 {
        Some(How::Unordered)
    } else {
        None
    }
}

/// A range to clear, and the entry's place in the call's copies.
pub(crate) struct Zero {
    pub(crate) copy: usize,
    sub: [u32; 6],
    how: How,
}

/// Counts since the last report: targets, unordered, left, of a kind that needs none.
static COUNT: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

/// Splits the discarding entries among `textures` (each of the copy `says` names): they lead to
/// the clear's layout now; the clears, and the barriers from there on.
pub(crate) fn split(
    list: &HostList,
    textures: &mut [Texture],
    says: &[(usize, bool)],
    copies: &[std::sync::Arc<HostTexture>],
) -> (Vec<Zero>, Vec<Texture>) {
    let (mut zeroes, mut onward) = (Vec::new(), Vec::new());
    if !on() {
        return (zeroes, onward);
    }
    let kinds = KINDS.read().unwrap_or_else(|e| e.into_inner());
    for (t, &(copy, _)) in textures.iter_mut().zip(says) {
        if !t.discards() {
            continue;
        }
        let Some(how) = how(copies[copy].flags(), list.on_compute()) else {
            COUNT[2].fetch_add(1, Relaxed);
            continue;
        };
        // SAFETY: a live texture.
        let desc = unsafe { copies[copy].texture.GetDesc() };
        if kinds.as_ref().is_some_and(|k| k.skip.contains(&kind_of(&desc, t.layout[1]))) {
            COUNT[3].fetch_add(1, Relaxed);
            continue;
        }
        COUNT[how as usize].fetch_add(1, Relaxed);
        onward.push(t.by_way_of(how == How::Target));
        zeroes.push(Zero { copy, sub: t.sub, how });
    }
    (zeroes, onward)
}

/// Records the clears of `zeroes`, behind the barriers [`split`] turned.
pub(crate) fn record(list: &HostList, zeroes: &[Zero], copies: &[std::sync::Arc<HostTexture>]) {
    let Some(host) = crate::host::host() else { return };
    list.note_gpu_work();
    crate::cardzones::own(list, "layer: discarded textures zeroed");
    let mut heaps_set = false;
    for z in zeroes {
        let copy = &copies[z.copy];
        // SAFETY: a live texture.
        let desc = unsafe { copy.texture.GetDesc() };
        let format = concrete(desc.Format);
        for (mip, first, slices) in ranges(z.sub, copy.shape(), &desc) {
            match z.how {
                How::Target => {
                    let view = target_view(&desc, format, mip, first, slices);
                    let rtv = host.rtv(0, Some(&copy.texture), Some(&view));
                    // SAFETY: an open list, a fresh view of a live texture in the target layout.
                    unsafe { list.list.ClearRenderTargetView(rtv, &[0.0; 4], None) };
                }
                How::Unordered => {
                    let Some(views) = views(&host.device) else { return };
                    if !heaps_set {
                        // SAFETY: an open list and a heap that lives for the process.
                        unsafe { list.list.SetDescriptorHeaps(&[Some(views.shown.clone())]) };
                        list.leave_pass_state();
                        heaps_set = true;
                    }
                    let view = unordered_view(&desc, format, mip, first, slices);
                    let slot = views.next.fetch_add(1, Relaxed) % VIEWS;
                    let at = |start: usize| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: start + (slot * views.step) as usize };
                    let gpu = D3D12_GPU_DESCRIPTOR_HANDLE { ptr: views.gpu + u64::from(slot * views.step) };
                    // SAFETY: slots of our heaps, a live texture in the unordered access layout; the
                    // slot is not taken again for `VIEWS` clears.
                    unsafe {
                        for start in [views.cpu, views.shown_cpu] {
                            host.device.CreateUnorderedAccessView(
                                &copy.texture,
                                None::<&ID3D12Resource>,
                                Some(&view),
                                at(start),
                            );
                        }
                        // (Bits, not numbers: zero whatever the format.)
                        list.list.ClearUnorderedAccessViewUint(gpu, at(views.cpu), &copy.texture, &[0; 4], &[]);
                    }
                }
            }
        }
    }
}

/// Clears before a slot is taken again: tens of frames' worth.
const VIEWS: u32 = 65_536;

struct Views {
    shown: ID3D12DescriptorHeap,
    _kept: ID3D12DescriptorHeap,
    cpu: usize,
    shown_cpu: usize,
    gpu: u64,
    step: u32,
    next: AtomicU32,
}
// SAFETY: descriptor heaps are free-threaded; slots are handed out by `next`.
unsafe impl Send for Views {}
// SAFETY: as above.
unsafe impl Sync for Views {}

fn views(device: &ID3D12Device) -> Option<&'static Views> {
    static MADE: OnceLock<Option<Views>> = OnceLock::new();
    MADE.get_or_init(|| {
        let kind = D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
        let heap = |flags| {
            let desc = D3D12_DESCRIPTOR_HEAP_DESC { Type: kind, NumDescriptors: VIEWS, Flags: flags, NodeMask: 0 };
            // SAFETY: plain heap creation.
            unsafe { device.CreateDescriptorHeap::<ID3D12DescriptorHeap>(&desc) }
        };
        let made = heap(D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE).and_then(|s| Ok((s, heap(D3D12_DESCRIPTOR_HEAP_FLAG_NONE)?)));
        match made {
            // SAFETY: live heaps of this device.
            Ok((shown, kept)) => unsafe {
                Some(Views {
                    cpu: kept.GetCPUDescriptorHandleForHeapStart().ptr,
                    shown_cpu: shown.GetCPUDescriptorHandleForHeapStart().ptr,
                    gpu: shown.GetGPUDescriptorHandleForHeapStart().ptr,
                    step: device.GetDescriptorHandleIncrementSize(kind),
                    shown,
                    _kept: kept,
                    next: AtomicU32::new(0),
                })
            },
            Err(e) => {
                tracing::error!(error = %e, "discarded textures: no descriptor heaps, they are not zeroed");
                None
            }
        }
    })
    .as_ref()
}

/// The (mip, first slice, slices) a barrier's range names, each cleared on its own.
fn ranges(sub: [u32; 6], shape: [u32; 3], desc: &D3D12_RESOURCE_DESC) -> Vec<(u32, u32, u32)> {
    let [mips, layers, _] = shape;
    let volume = desc.Dimension == D3D12_RESOURCE_DIMENSION_TEXTURE3D;
    let layers = if volume { 1 } else { layers.max(1) };
    if sub[0] == u32::MAX {
        return (0..mips).map(|m| (m, 0, layers)).collect();
    }
    // (No mips named: the first number is one subresource.)
    if sub[1] == 0 {
        let (mip, slice) = (sub[0] % mips.max(1), sub[0] / mips.max(1));
        return if slice < layers { vec![(mip, slice, 1)] } else { Vec::new() };
    }
    let first = sub[2].min(layers - 1);
    let slices = sub[3].clamp(1, layers - first);
    (sub[0]..(sub[0] + sub[1]).min(mips)).map(|m| (m, first, slices)).collect()
}

fn is_array(desc: &D3D12_RESOURCE_DESC) -> bool {
    desc.DepthOrArraySize > 1
}

fn target_view(desc: &D3D12_RESOURCE_DESC, format: DXGI_FORMAT, mip: u32, first: u32, slices: u32) -> D3D12_RENDER_TARGET_VIEW_DESC {
    let mut v = D3D12_RENDER_TARGET_VIEW_DESC { Format: format, ..Default::default() };
    let many = desc.SampleDesc.Count > 1;
    if desc.Dimension == D3D12_RESOURCE_DIMENSION_TEXTURE3D {
        v.ViewDimension = D3D12_RTV_DIMENSION_TEXTURE3D;
        v.Anonymous.Texture3D = D3D12_TEX3D_RTV { MipSlice: mip, FirstWSlice: 0, WSize: u32::MAX };
    } else if many && is_array(desc) {
        v.ViewDimension = D3D12_RTV_DIMENSION_TEXTURE2DMSARRAY;
        v.Anonymous.Texture2DMSArray = D3D12_TEX2DMS_ARRAY_RTV { FirstArraySlice: first, ArraySize: slices };
    } else if many {
        v.ViewDimension = D3D12_RTV_DIMENSION_TEXTURE2DMS;
    } else if is_array(desc) {
        v.ViewDimension = D3D12_RTV_DIMENSION_TEXTURE2DARRAY;
        v.Anonymous.Texture2DArray = D3D12_TEX2D_ARRAY_RTV { MipSlice: mip, FirstArraySlice: first, ArraySize: slices, PlaneSlice: 0 };
    } else {
        v.ViewDimension = D3D12_RTV_DIMENSION_TEXTURE2D;
        v.Anonymous.Texture2D = D3D12_TEX2D_RTV { MipSlice: mip, PlaneSlice: 0 };
    }
    v
}

fn unordered_view(desc: &D3D12_RESOURCE_DESC, format: DXGI_FORMAT, mip: u32, first: u32, slices: u32) -> D3D12_UNORDERED_ACCESS_VIEW_DESC {
    let mut v = D3D12_UNORDERED_ACCESS_VIEW_DESC { Format: format, ..Default::default() };
    if desc.Dimension == D3D12_RESOURCE_DIMENSION_TEXTURE3D {
        v.ViewDimension = D3D12_UAV_DIMENSION_TEXTURE3D;
        v.Anonymous.Texture3D = D3D12_TEX3D_UAV { MipSlice: mip, FirstWSlice: 0, WSize: u32::MAX };
    } else if is_array(desc) {
        v.ViewDimension = D3D12_UAV_DIMENSION_TEXTURE2DARRAY;
        v.Anonymous.Texture2DArray = D3D12_TEX2D_ARRAY_UAV { MipSlice: mip, FirstArraySlice: first, ArraySize: slices, PlaneSlice: 0 };
    } else {
        v.ViewDimension = D3D12_UAV_DIMENSION_TEXTURE2D;
        v.Anonymous.Texture2D = D3D12_TEX2D_UAV { MipSlice: mip, PlaneSlice: 0 };
    }
    v
}

/// A format a view may have for a texture made typeless, by family; others as they are.
fn concrete(format: DXGI_FORMAT) -> DXGI_FORMAT {
    DXGI_FORMAT(match format.0 {
        1 => 2,
        5 => 6,
        9 => 10,
        15 => 16,
        23 => 24,
        27 => 28,
        33 => 34,
        39 => 41,
        48 => 49,
        53 => 54,
        60 => 61,
        90 => 87,
        92 => 88,
        other => other,
    })
}

/// With the card's times: the discards a frame.
pub(crate) fn report(frames: f64) {
    if !on() {
        return;
    }
    let c: [f64; 4] = std::array::from_fn(|i| COUNT[i].swap(0, Relaxed) as f64 / frames);
    tracing::info!(
        "discarded textures (LARP_CARD_TIMES), per frame: {:.1} zeroed as targets, {:.1} by unordered access, {:.1} left (depth, or neither use), {:.1} of kinds that need none",
        c[0],
        c[1],
        c[2],
        c[3]
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_texture_is_cleared_by_what_the_list_can_do() {
        assert_eq!(how(TARGET | UNORDERED, false), Some(How::Target));
        assert_eq!(how(TARGET | UNORDERED, true), Some(How::Unordered));
        assert_eq!(how(TARGET, true), None);
        assert_eq!(how(UNORDERED, false), Some(How::Unordered));
        assert_eq!(how(DEPTH | UNORDERED, false), None);
        assert_eq!(how(0, false), None);
    }

    #[test]
    fn a_range_names_its_mips_and_slices() {
        let flat = D3D12_RESOURCE_DESC { Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D, DepthOrArraySize: 3, ..Default::default() };
        let whole = [u32::MAX, 0, 0, 0, 0, 0];
        assert_eq!(ranges(whole, [2, 3, 1], &flat), [(0, 0, 3), (1, 0, 3)]);
        // One subresource: mip 1 of slice 2.
        assert_eq!(ranges([5, 0, 0, 0, 0, 0], [2, 3, 1], &flat), [(1, 2, 1)]);
        assert_eq!(ranges([1, 4, 1, 9, 0, 1], [3, 3, 1], &flat), [(1, 1, 2), (2, 1, 2)]);
        let volume = D3D12_RESOURCE_DESC { Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE3D, DepthOrArraySize: 13, ..Default::default() };
        assert_eq!(ranges(whole, [1, 1, 1], &volume), [(0, 0, 1)]);
    }

    #[test]
    fn the_list_is_read_against_the_sizes() {
        assert_eq!(side("1024", 1, 1), Some([1024; 2]));
        assert_eq!(side("r", 1280, 1920), Some([1280; 2]));
        assert_eq!(side("o/8", 720, 1084), Some([135, 136]));
        assert_eq!(side("ceil(r/64)", 720, 1080), Some([12; 2]));
        assert_eq!(side("floor(r/64)", 720, 1080), Some([11; 2]));
        assert_eq!(side("x/2", 1, 1), None);
        // A row marked 1 wins over a row marked 0 of the same kind, and so does "?".
        let rows = "# c\n1\t0\t10\tr\tr\t1\t1\t1\t0x3\n2\t1\t10\t1280\t720\t1\t1\t1\t0x3\n3\t0\t26\to/4\to/4\t1\t1\t1\t0x2";
        let skip = kinds_at(rows, [1280, 720], [1920, 1080]);
        assert_eq!(skip.into_iter().collect::<Vec<_>>(), [[26, 480, 270, 1, 1, 1, 2]]);
        let all = kinds_at(include_str!("discard_classes.txt"), [1280, 720], [1920, 1080]);
        assert!(all.len() > 200, "{}", all.len());
    }

    #[test]
    fn typeless_formats_get_one_of_their_family() {
        for (made, view) in [(9, 10), (27, 28), (39, 41), (26, 26), (90, 87)] {
            assert_eq!(concrete(DXGI_FORMAT(made)).0, view);
        }
    }
}
