//! Which of the layer's memory lies on the card, measured (`LARP_VRAM_PROBE=1`, a diagnostic).
//!
//! The system says how many bytes of a process lie on the card, never which. A card over its budget
//! has some of its heaps moved to the PC's memory, and what reads those is slow. Reading over the bus
//! is several times slower than reading the card's own memory, so a timed copy out of each heap tells
//! where it lies: every few seconds a queue of the probe's own copies a piece of every heap and
//! committed resource the account ([`crate::hostmem`]) knows, between two timestamps.
//!
//! What it sees is what the layer allocates. The driver's own memory (programs, descriptor heaps) is
//! in no list here. The copies only read. While on it holds a reference to each object, let go within
//! a pass of the last other holder's.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use windows::Win32::Foundation::HANDLE;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_UNKNOWN, DXGI_SAMPLE_DESC};
use windows::Win32::System::Threading::{CreateEventW, INFINITE, WaitForSingleObject};
use windows::core::Interface;

/// The most bytes copied out of one object a measurement.
const SAMPLE: u64 = 1 << 20;
/// Bytes read of each object where the probe watches for the game's sake ([`repairs`]).
const LIGHT: u64 = 128 << 10;
/// An object so small tells nothing: its copy takes longer to begin than to read.
const LEAST: u64 = 48 << 10;
/// Measurements of one object a pass; the fastest counts, a busy card only slows them.
const TRIES: usize = 3;
/// Objects measured in one submission.
const BATCH: usize = 32;
/// Copies slower than this many bytes a microsecond came over the bus (a PCIe 4.0 x8 link: 16,000 at most).
const BUS: f64 = 15_500.0;

/// Each pass said in the log.
fn told() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("LARP_VRAM_PROBE").is_ok_and(|v| v.trim() == "1"))
}

/// Whether what lies off the card is brought back when there is room (`LARP_VRAM_REPAIR=1`). The system moves memory
/// off a full card and leaves it there when there is room again, so the rate stays down until the game is started
/// anew. Looking for it costs a full card dear, so it is looked for only when the frames show it ([`watch`]).
fn repairs() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("LARP_VRAM_REPAIR").is_ok_and(|v| v.trim() == "1"))
}

/// `LARP_VRAM_LIST=1`: what the objects are, by description, in the log; nothing is read.
fn lists() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("LARP_VRAM_LIST").is_ok_and(|v| v.trim() == "1"))
}

pub(crate) fn on() -> bool {
    told() || repairs() || lists()
}

fn list() {
    let mut by: BTreeMap<String, [u64; 2]> = BTreeMap::new();
    for k in KNOWN.lock().unwrap_or_else(|e| e.into_inner()).iter() {
        let what = match &k.what {
            What::Heap(_) => format!("{} heap of {} KB", k.class, k.bytes >> 10),
            What::Resource(r) => {
                // SAFETY: a plain query.
                let d = unsafe { r.GetDesc() };
                format!(
                    "{} {}x{}x{} m{} f{} s{} {:#x}",
                    k.class, d.Width, d.Height, d.DepthOrArraySize, d.MipLevels, d.Format.0, d.SampleDesc.Count, d.Flags.0
                )
            }
        };
        let b = by.entry(what).or_default();
        b[0] += 1;
        b[1] += k.bytes;
    }
    let mut by: Vec<_> = by.into_iter().collect();
    by.sort_by_key(|b| std::cmp::Reverse(b.1[1]));
    for part in by.chunks(30).take(4) {
        let text = part.iter().map(|(k, b)| format!("{:.1} MB {}x [{k}]", b[1] as f64 / 1048576.0, b[0])).collect::<Vec<_>>();
        tracing::info!("vram list: {}", text.join("; "));
    }
}

/// The layer's own work on the card, in milliseconds a frame, from which something it reads each frame is off the card:
/// under 2 as a rule on an RX 6600, 7 to 17 when the rate had fallen and stayed down.
const SLOW_MS: f64 = 5.0;
/// Reports in a row (five seconds each) before the card is looked at.
const SLOW_REPORTS: u32 = 2;
/// Reports between two looks, and the most once looks find nothing.
const REST: u32 = 12;
const MOST_REST: u32 = 60;

/// Says when to look for memory off the card, from the reports of the frames.
struct Watch {
    slow: u32,
    rest: u32,
    pause: u32,
}

impl Watch {
    const NEW: Watch = Watch { slow: 0, rest: 0, pause: REST };

    fn report(&mut self, own_ms: f64, draws: f64) -> bool {
        self.rest = self.rest.saturating_sub(1);
        // A menu or a load says nothing.
        self.slow = if draws >= 1000.0 && own_ms >= SLOW_MS { self.slow + 1 } else { 0 };
        if self.slow < SLOW_REPORTS || self.rest > 0 {
            return false;
        }
        (self.slow, self.rest) = (0, self.pause);
        true
    }

    fn looked(&mut self, brought_back: bool) {
        self.pause = if brought_back { REST } else { (self.pause * 2).min(MOST_REST) };
        self.rest = self.pause;
    }
}

static WATCH: Mutex<Watch> = Mutex::new(Watch::NEW);
static DUE: AtomicBool = AtomicBool::new(false);

/// Told at every report of the frames: the layer's own work on the card and the draws, a frame.
pub(crate) fn watch(own_ms: f64, draws: f64) {
    if repairs() && WATCH.lock().unwrap_or_else(|e| e.into_inner()).report(own_ms, draws) {
        tracing::info!(own_ms, "vram repair: the frames read memory that is off the card; looking for it");
        DUE.store(true, Relaxed);
    }
}

/// Tenths of a second between two passes.
fn every() -> u32 {
    static N: OnceLock<u32> = OnceLock::new();
    *N.get_or_init(|| std::env::var("LARP_VRAM_PROBE_S").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(4u32).clamp(1, 600) * 10)
}

/// Bytes read of an object a measurement.
fn sample() -> u64 {
    if repairs() { LIGHT } else { SAMPLE }
}

enum What {
    Heap(ID3D12Heap),
    Resource(ID3D12Resource),
}

struct Known {
    what: What,
    class: String,
    bytes: u64,
}

// SAFETY: D3D12 objects are free-threaded.
unsafe impl Send for Known {}

static KNOWN: Mutex<Vec<Known>> = Mutex::new(Vec::new());

pub(crate) fn heap(class: &str, heap: &ID3D12Heap, bytes: u64) {
    if on() {
        note(Known { what: What::Heap(heap.clone()), class: class.into(), bytes });
    }
}

pub(crate) fn resource(class: &str, resource: &ID3D12Resource, bytes: u64) {
    if on() {
        note(Known { what: What::Resource(resource.clone()), class: class.into(), bytes });
    }
}

fn note(k: Known) {
    KNOWN.lock().unwrap_or_else(|e| e.into_inner()).push(k);
    static START: std::sync::Once = std::sync::Once::new();
    START.call_once(|| {
        let _ = std::thread::Builder::new().name("larp-vram-probe".into()).spawn(run);
    });
}

/// Whether the probe holds the last reference to `k`.
fn ours_alone(k: &Known) -> bool {
    let unknown: windows::core::Result<windows::core::IUnknown> = match &k.what {
        What::Heap(h) => h.cast(),
        What::Resource(r) => r.cast(),
    };
    let Ok(unknown) = unknown else { return false };
    let raw = unknown.as_raw();
    // SAFETY: a live object, `unknown` holding a reference of its own over both calls.
    let left = unsafe {
        let table = *raw.cast::<*const [unsafe extern "system" fn(*mut std::ffi::c_void) -> u32; 3]>();
        let add = (*table)[1];
        let release = (*table)[2];
        add(raw);
        release(raw)
    };
    // `unknown` and the list's own.
    left <= 2
}

struct Gear {
    device: ID3D12Device,
    queue: ID3D12CommandQueue,
    allocator: ID3D12CommandAllocator,
    list: ID3D12GraphicsCommandList,
    fence: ID3D12Fence,
    event: HANDLE,
    value: u64,
    stamps: ID3D12QueryHeap,
    back: ID3D12Resource,
    read: *const u64,
    into: ID3D12Resource,
    per_us: f64,
}

fn buffer_desc(bytes: u64) -> D3D12_RESOURCE_DESC {
    D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: bytes,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        ..Default::default()
    }
}

fn gear() -> Option<Gear> {
    let device = crate::host::host()?.device.clone();
    // SAFETY: plain creations; the read-back buffer stays mapped.
    unsafe {
        let queue: ID3D12CommandQueue = device
            .CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_COMPUTE, ..Default::default() })
            .ok()?;
        let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_COMPUTE).ok()?;
        let list: ID3D12GraphicsCommandList =
            device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_COMPUTE, &allocator, None).ok()?;
        list.Close().ok()?;
        let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).ok()?;
        let event = CreateEventW(None, false, false, None).ok()?;
        let mut stamps: Option<ID3D12QueryHeap> = None;
        let count = (BATCH * TRIES * 2) as u32;
        device
            .CreateQueryHeap(
                &D3D12_QUERY_HEAP_DESC { Type: D3D12_QUERY_HEAP_TYPE_TIMESTAMP, Count: count, NodeMask: 0 },
                &mut stamps,
            )
            .ok()?;
        let mut back: Option<ID3D12Resource> = None;
        let mut into: Option<ID3D12Resource> = None;
        let heap = |t| D3D12_HEAP_PROPERTIES { Type: t, ..Default::default() };
        device
            .CreateCommittedResource(
                &heap(D3D12_HEAP_TYPE_READBACK),
                D3D12_HEAP_FLAG_NONE,
                &buffer_desc(u64::from(count) * 8),
                D3D12_RESOURCE_STATE_COPY_DEST,
                None,
                &mut back,
            )
            .ok()?;
        device
            .CreateCommittedResource(
                &heap(D3D12_HEAP_TYPE_DEFAULT),
                D3D12_HEAP_FLAG_NONE,
                &buffer_desc(4 * SAMPLE),
                D3D12_RESOURCE_STATE_COPY_DEST,
                None,
                &mut into,
            )
            .ok()?;
        let back = back?;
        let into = into?;
        crate::residency_priority::set_resource(&device, &into, crate::residency_priority::Priority::Critical);
        let mut read = std::ptr::null_mut();
        back.Map(0, None, Some(&mut read)).ok()?;
        let per_us = queue.GetTimestampFrequency().ok()? as f64 / 1e6;
        Some(Gear {
            device,
            queue,
            allocator,
            list,
            fence,
            event,
            value: 0,
            stamps: stamps?,
            back,
            read: read.cast(),
            into,
            per_us,
        })
    }
}

/// The probe's own resource over the first bytes of `heap`, of a kind the heap allows.
fn view(device: &ID3D12Device, heap: &ID3D12Heap) -> Option<ID3D12Resource> {
    // SAFETY: a plain query.
    let desc = unsafe { heap.GetDesc() };
    let flags = desc.Flags.0 as u32;
    let (no_buffers, no_targets, no_others) = (flags & 0x4 != 0, flags & 0x40 != 0, flags & 0x80 != 0);
    let made = if no_buffers {
        D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Width: 512,
            Height: 512,
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Flags: if no_others && !no_targets {
                D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET
            } else {
                D3D12_RESOURCE_FLAG_NONE
            },
            ..Default::default()
        }
    } else {
        buffer_desc(SAMPLE.min(desc.SizeInBytes))
    };
    let mut out: Option<ID3D12Resource> = None;
    // SAFETY: a placed resource over a live heap, only ever read.
    unsafe {
        device.CreatePlacedResource(heap, 0, &made, D3D12_RESOURCE_STATE_COPY_SOURCE, None, &mut out).ok()?;
    }
    out
}

/// Records the copy of about [`SAMPLE`] bytes out of `from`; the bytes, or `None` for a kind not copied.
fn copy(g: &Gear, from: &ID3D12Resource) -> Option<u64> {
    // SAFETY: a plain query.
    let desc = unsafe { from.GetDesc() };
    if desc.Dimension == D3D12_RESOURCE_DIMENSION_BUFFER {
        let n = desc.Width.min(sample());
        // SAFETY: both buffers live until the fence; ranges within them.
        unsafe { g.list.CopyBufferRegion(&g.into, 0, from, 0, n) };
        return Some(n);
    }
    if desc.SampleDesc.Count > 1 || desc.Flags.0 as u32 & 0x2 != 0 || desc.Format == DXGI_FORMAT_UNKNOWN {
        return None;
    }
    let mut part = desc;
    let side = if repairs() { 192 } else { 512 };
    part.Width = desc.Width.min(side);
    part.Height = desc.Height.min(side as u32);
    part.DepthOrArraySize =
        if desc.Dimension == D3D12_RESOURCE_DIMENSION_TEXTURE3D { desc.DepthOrArraySize.min(8) } else { 1 };
    part.MipLevels = 1;
    part.Alignment = 0;
    part.Flags = D3D12_RESOURCE_FLAG_NONE;
    let mut foot = D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default();
    let mut total = 0u64;
    // SAFETY: plain queries and a copy between live resources; the footprint fits the target.
    unsafe {
        g.device.GetCopyableFootprints(&part, 0, 1, 0, Some(&mut foot), None, None, Some(&mut total));
        if total == 0 || total > 4 * SAMPLE {
            return None;
        }
        let to = D3D12_TEXTURE_COPY_LOCATION {
            pResource: std::mem::transmute_copy(&g.into),
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: foot },
        };
        let source = D3D12_TEXTURE_COPY_LOCATION {
            pResource: std::mem::transmute_copy(from),
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
        };
        let within = D3D12_BOX {
            left: 0,
            top: 0,
            front: 0,
            right: part.Width as u32,
            bottom: part.Height,
            back: u32::from(part.DepthOrArraySize),
        };
        g.list.CopyTextureRegion(&to, 0, 0, 0, &source, Some(&within));
    }
    Some(total)
}

/// Makes the copies before it end before those after it.
fn between(g: &Gear) {
    let turn = |before, after| D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
        Anonymous: D3D12_RESOURCE_BARRIER_0 {
            Transition: std::mem::ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                // SAFETY: a borrow for the call, never released through the barrier.
                pResource: unsafe { std::mem::transmute_copy(&g.into) },
                Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                StateBefore: before,
                StateAfter: after,
            }),
        },
    };
    // SAFETY: an open list and its own buffer.
    unsafe {
        g.list.ResourceBarrier(&[turn(D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_COPY_SOURCE)]);
        g.list.ResourceBarrier(&[turn(D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_COPY_DEST)]);
    }
}

/// Bytes a microsecond read out of each of `from`; 0: not measured.
fn measure(g: &mut Gear, from: &[ID3D12Resource]) -> Option<Vec<f64>> {
    let mut bytes = vec![0u64; from.len()];
    // SAFETY: the allocator's last list is done (the fence below), every object lives until this one is.
    unsafe {
        g.allocator.Reset().ok()?;
        g.list.Reset(&g.allocator, None).ok()?;
        for t in 0..TRIES {
            for (i, r) in from.iter().enumerate() {
                let q = ((t * from.len() + i) * 2) as u32;
                between(g);
                g.list.EndQuery(&g.stamps, D3D12_QUERY_TYPE_TIMESTAMP, q);
                let mut n = 0;
                // A small one is read over again until the time means something.
                while n < LEAST {
                    let Some(b) = copy(g, r) else { break };
                    n += b;
                    between(g);
                }
                bytes[i] = n;
                g.list.EndQuery(&g.stamps, D3D12_QUERY_TYPE_TIMESTAMP, q + 1);
            }
        }
        let used = (TRIES * from.len() * 2) as u32;
        g.list.ResolveQueryData(&g.stamps, D3D12_QUERY_TYPE_TIMESTAMP, 0, used, &g.back, 0);
        g.list.Close().ok()?;
        g.queue.ExecuteCommandLists(&[Some(g.list.cast().ok()?)]);
        g.value += 1;
        g.queue.Signal(&g.fence, g.value).ok()?;
        g.fence.SetEventOnCompletion(g.value, g.event).ok()?;
        WaitForSingleObject(g.event, INFINITE);
        Some(
            (0..from.len())
                .map(|i| {
                    let us = (0..TRIES)
                        .map(|t| {
                            let q = (t * from.len() + i) * 2;
                            g.read.add(q + 1).read_volatile().wrapping_sub(g.read.add(q).read_volatile()) as f64 / g.per_us
                        })
                        .fold(f64::MAX, f64::min);
                    if bytes[i] == 0 || us <= 0.0 { 0.0 } else { bytes[i] as f64 / us }
                })
                .collect(),
        )
    }
}

fn run() {
    let mut gear = None;
    let mut last = 0u64;
    loop {
        // The references given up soon after the last other holder's: the memory goes with them.
        // (`LARP_VRAM_PROBE_S`: seconds between passes. Reading memory that is off the card brings it back and
        // sends other memory off: the passes of a full card tell of themselves.)
        // Looked at every second where only the frames say when.
        for _ in 0..if told() || lists() { every() } else { 10 } {
            std::thread::sleep(Duration::from_millis(100));
            let gone: Vec<Known> = {
                let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
                let mut gone = Vec::new();
                let mut i = 0;
                while i < known.len() {
                    if ours_alone(&known[i]) { gone.push(known.swap_remove(i)) } else { i += 1 }
                }
                gone
            };
            drop(gone);
        }
        // For the game's sake: only when the frames show it, and not while nothing is drawn.
        let frame = crate::frame::current();
        if repairs() && !told() && !lists() && (frame == last || !DUE.swap(false, Relaxed)) {
            last = frame;
            continue;
        }
        last = frame;
        if lists() {
            list();
            continue;
        }
        if gear.is_none() {
            gear = gear_or_say();
        }
        let Some(g) = &mut gear else { continue };
        pass(g);
    }
}

fn gear_or_say() -> Option<Gear> {
    let g = gear();
    if g.is_none() {
        tracing::warn!("vram probe: no queue of its own yet");
    }
    g
}

fn pass(g: &mut Gear) {
    // Held until the pass is measured, let go after the views: a view placed in a heap does not keep it.
    let mut held: Vec<ID3D12Heap> = Vec::new();
    let mut from: Vec<(String, u64, ID3D12Resource, Option<ID3D12Pageable>)> = Vec::new();
    {
        let known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
        for k in known.iter() {
            let r = match &k.what {
                What::Resource(r) => Some(r.clone()),
                What::Heap(h) => {
                    held.push(h.clone());
                    view(&g.device, h)
                }
            };
            let whole = match &k.what {
                What::Heap(h) => h.cast().ok(),
                What::Resource(r) => r.cast().ok(),
            };
            if let Some(r) = r {
                from.push((k.class.clone(), k.bytes, r, whole));
            }
        }
    }
    for (heap, bytes) in crate::texheap::held_heaps() {
        if let Some(v) = view(&g.device, &heap) {
            from.push(("Streamed heap".into(), bytes, v, heap.cast().ok()));
        }
        held.push(heap);
    }
    let mut away: BTreeMap<String, [u64; 2]> = BTreeMap::new();
    let mut all: BTreeMap<String, [u64; 2]> = BTreeMap::new();
    let mut slow = Vec::new();
    let mut off: Vec<(u64, String, ID3D12Pageable)> = Vec::new();
    let mut speeds: Vec<f64> = Vec::new();
    for batch in from.chunks(BATCH) {
        let list: Vec<ID3D12Resource> = batch.iter().map(|b| b.2.clone()).collect();
        let Some(speed) = measure(g, &list) else { return };
        if repairs() {
            std::thread::sleep(Duration::from_millis(4));
        }
        for ((class, bytes, r, whole), s) in batch.iter().zip(speed) {
            let short = class.split(':').next().unwrap_or(class).to_owned();
            let a = all.entry(short.clone()).or_default();
            a[0] += 1;
            a[1] += bytes;
            if s == 0.0 {
                let u = away.entry(format!("{short} not measured")).or_default();
                u[0] += 1;
                u[1] += bytes;
                continue;
            }
            speeds.push(s);
            if s < BUS {
                if let Some(whole) = whole
                    && *bytes >= 256 << 10
                {
                    off.push((*bytes, short.clone(), whole.clone()));
                }
                let u = away.entry(short).or_default();
                u[0] += 1;
                u[1] += bytes;
                // SAFETY: a plain query.
                let d = unsafe { r.GetDesc() };
                slow.push(format!(
                    "{class} {:.1} MB {:.0} ({}x{} f{} flags {:#x})",
                    *bytes as f64 / 1048576.0,
                    s,
                    d.Width,
                    d.Height,
                    d.Format.0,
                    d.Flags.0
                ));
            }
        }
    }
    if repairs() {
        let back = repair(off);
        WATCH.lock().unwrap_or_else(|e| e.into_inner()).looked(back);
    }
    if !told() {
        return;
    }
    speeds.sort_by(f64::total_cmp);
    let at = |p: usize| speeds.get(speeds.len() * p / 100).copied().unwrap_or(0.0);
    let line = |m: &BTreeMap<String, [u64; 2]>| {
        m.iter().map(|(k, v)| format!("{k}: {} / {} MB", v[0], v[1] >> 20)).collect::<Vec<_>>().join(", ")
    };
    tracing::info!(
        "vram probe: frame {}, {} objects; MB/s by percentile 1/5/25/50/90: {:.0}/{:.0}/{:.0}/{:.0}/{:.0}; read over the bus: \
         [{}]; all: [{}]",
        crate::frame::current(),
        speeds.len(),
        at(1),
        at(5),
        at(25),
        at(50),
        at(90),
        line(&away),
        line(&all)
    );
    drop(from);
    drop(held);
    if !slow.is_empty() {
        slow.truncate(60);
        tracing::info!("vram probe: the slow ones, MB/s: {}", slow.join("; "));
    }
    tracing::info!("vram probe: the layer's heaps: {}", crate::heaps::fill_line());
}

/// The order memory off the card is brought back in: what every frame reads first, streamed textures last.
fn rank(class: &str) -> usize {
    ["FedHeap", "Bind", "AliasPool", "CardTilesFixed", "Copies", "Card heap", "Textures", "CardGeometryTiles"]
        .iter()
        .position(|k| class.starts_with(k))
        .unwrap_or(usize::MAX)
}

/// Brings what lies off the card back while there is room under the system's budget.
/// Whether any came back. Only what the layer's own lists use: frame generation's queue is not one [`crate::residency::bring_back`] waits for.
fn repair(mut off: Vec<(u64, String, ID3D12Pageable)>) -> bool {
    /// Less than this off the card is not worth the pause.
    const WORTH: u64 = 24 << 20;
    /// Left free under the budget.
    const SPARE: u64 = 96 << 20;
    off.retain(|o| !["FrameGen", "Sharpen", "Diagnostics"].iter().any(|k| o.1.starts_with(k)));
    let all: u64 = off.iter().map(|o| o.0).sum();
    let Some([budget, used, _, shared]) = crate::host::host().and_then(|h| h.video_memory()) else { return false };
    if all < WORTH {
        tracing::info!(off_card_mb = all >> 20, used_mb = used >> 20, budget_mb = budget >> 20, "vram repair: too little of ours is off the card to be the cause");
        return false;
    }
    let mut room = budget.saturating_sub(used).saturating_sub(SPARE);
    off.sort_by_key(|o| rank(&o.1));
    let mut back = Vec::new();
    let mut bytes = 0;
    let mut by: BTreeMap<String, u64> = BTreeMap::new();
    for (size, class, object) in off {
        if size <= room {
            room -= size;
            bytes += size;
            *by.entry(class).or_default() += size >> 20;
            back.push(object);
        }
    }
    let took = if bytes >= WORTH { crate::residency::bring_back(&back) } else { None };
    tracing::info!(
        off_card_mb = all >> 20,
        chosen_mb = bytes >> 20,
        objects = back.len(),
        took_ms = ?took.map(|t| t.as_millis()),
        used_mb = used >> 20,
        budget_mb = budget >> 20,
        shared_mb = shared >> 20,
        "vram repair: {by:?}"
    );
    took.is_some()
}

pub(crate) fn lines() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("LARP_VRAM_LINE").is_ok_and(|v| v.trim() == "1"))
}

/// `LARP_VRAM_LINE=1`: a line a second of what the card's memory holds by pool, for the moments the
/// half-minute summary misses.
pub(crate) fn start_line() {
    static START: std::sync::Once = std::sync::Once::new();
    START.call_once(|| {
        if !lines() {
            return;
        }
        let _ = std::thread::Builder::new().name("larp-vram-line".into()).spawn(|| {
            let mut n = 0u32;
            loop {
                std::thread::sleep(Duration::from_secs(1));
                let Some([budget, used, _, shared]) = crate::host::host().and_then(|h| h.video_memory()) else { continue };
                let a = crate::hostmem::now();
                let card = crate::hostmem::Place::Card;
                let pools = a.largest(card).iter().map(|(p, b)| format!("{p:?} {}", b >> 20)).collect::<Vec<_>>().join(" ");
                tracing::info!(
                    "vram line: used {} of {}, pc {}; {pools}; free {} (streamed {}); unnamed {}; card heaps by pool: {}",
                    used >> 20,
                    budget >> 20,
                    shared >> 20,
                    a.free[card as usize] >> 20,
                    a.streamed_free >> 20,
                    (used as i64 - a.total(card) as i64) >> 20,
                    crate::heaps::owners_line()
                );
                n += 1;
                if n % 5 == 0 {
                    tracing::info!("vram slabs: {}; heaps: {}", crate::rt::slabs_line(), crate::heaps::fill_line());
                }
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_looks_when_the_frames_stay_slow_and_not_too_often() {
        let mut w = Watch::NEW;
        // The user's play of 2026-12-27: fine, then down for good.
        assert!(![0.4, 0.8, 2.1, 1.1, 0.4, 1.5, 2.4].iter().any(|ms| w.report(*ms, 5000.0)));
        assert!(!w.report(7.2, 5000.0) && w.report(9.0, 5000.0));
        // Nothing found: half as often, down to every five minutes.
        w.looked(false);
        let next = |w: &mut Watch| (1..200).find(|_| w.report(9.0, 5000.0)).unwrap();
        assert_eq!(next(&mut w), 24);
        w.looked(false);
        w.looked(false);
        assert_eq!(next(&mut w), 60);
        w.looked(true);
        assert_eq!(next(&mut w), 12);
    }

    #[test]
    fn a_single_slow_moment_or_a_menu_is_no_reason() {
        let mut w = Watch::NEW;
        assert!((0..20).all(|k| !w.report(if k % 2 == 0 { 12.0 } else { 1.0 }, 5000.0)));
        assert!((0..20).all(|_| !w.report(12.0, 90.0)));
    }

    #[test]
    fn what_every_frame_reads_comes_back_first() {
        assert!(rank("FedHeap heap") < rank("Copies") && rank("Copies") < rank("Streamed heap"));
    }
}
