use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use super::*;

pub(crate) struct QueueGate(ID3D12Fence, Sender<()>);

impl QueueGate {
    pub(crate) fn new(host: &Host, queue: usize, timeout: Duration) -> Self {
        Self::on_queue(host, &host.queues[queue], timeout)
    }

    fn on_queue(host: &Host, queue: &ID3D12CommandQueue, timeout: Duration) -> Self {
        let fence: ID3D12Fence =
            unsafe { host.device.CreateFence(0, D3D12_FENCE_FLAG_NONE) }.unwrap();
        unsafe { queue.Wait(&fence, 1) }.unwrap();
        let (cancel, stopped) = channel();
        let watchdog_fence = fence.clone();
        // Keep a synchronous submission from hanging the suite if it
        // incorrectly waits for this queue before the test can resume it.
        std::thread::spawn(move || {
            if stopped.recv_timeout(timeout).is_err() {
                let _ = unsafe { watchdog_fence.Signal(1) };
            }
        });
        Self(fence, cancel)
    }

    pub(crate) fn is_closed(&self) -> bool {
        unsafe { self.0.GetCompletedValue() == 0 }
    }
}

impl Drop for QueueGate {
    fn drop(&mut self) {
        let result = unsafe { self.0.Signal(1) };
        let _ = self.1.send(());
        if !std::thread::panicking() {
            result.expect("release the host queue gate");
        }
    }
}

#[derive(Debug)]
pub(crate) struct QueueState {
    pub signalled: u64,
    pub completed: u64,
    pub waited_for_other: u64,
}

pub(crate) fn queue_state(host: &Host, queue: usize) -> QueueState {
    QueueState {
        signalled: host.signalled[queue].load(Ordering::Acquire),
        completed: unsafe { host.fences[queue].GetCompletedValue() },
        waited_for_other: host.waited.lock().unwrap_or_else(|e| e.into_inner())[queue],
    }
}

pub(crate) fn adapter_name(host: &Host) -> String {
    let adapter = host
        .adapter
        .as_ref()
        .expect("identify the test's D3D12 adapter");
    let description = unsafe { adapter.GetDesc1() }.expect("describe the test's D3D12 adapter");
    String::from_utf16_lossy(&description.Description)
        .trim_end_matches('\0')
        .to_owned()
}

#[test]
#[ignore = "requires a D3D12 adapter with graphics and copy queues"]
fn sparse_unmap_waits_for_pending_copies() {
    let host = host().expect("a D3D12 device with enhanced barriers");
    println!("D3D12 adapter: {}", adapter_name(host));
    let _submission = host.submitted.lock().unwrap();
    let gate = QueueGate::on_queue(host, &host.copy_queue, Duration::from_secs(5));
    let progress: ID3D12Fence =
        unsafe { host.device.CreateFence(0, D3D12_FENCE_FLAG_NONE) }.unwrap();

    // Publish the queued gate through the same fence as an outstanding upload.
    COPIES_UNSIGNALLED.store(true, Ordering::Relaxed);
    host.signal_copies();
    let pending = host.copy_sent.load(Ordering::Acquire);

    host.tiles_send(false, |graphics| {
        unsafe { graphics.Signal(&progress, 1) }.unwrap()
    });
    wait_for_marker(&progress, 1);
    assert!(gate.is_closed(), "a new mapping waited for the copy queue");

    host.tiles_send(true, |graphics| {
        assert_eq!(
            host.copy_waited.lock().unwrap()[crate::queues::GRAPHICS],
            pending,
            "the unmap reached the graphics queue before the copy wait"
        );
        unsafe { graphics.Signal(&progress, 2) }.unwrap();
    });
    assert!(unsafe { host.copy_fence.GetCompletedValue() } < pending);
    assert_eq!(unsafe { progress.GetCompletedValue() }, 1);

    drop(gate);
    wait_for_marker(&progress, 2);
    assert!(unsafe { host.copy_fence.GetCompletedValue() } >= pending);
}

fn wait_for_marker(fence: &ID3D12Fence, value: u64) {
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        let completed = unsafe { fence.GetCompletedValue() };
        assert_ne!(
            completed,
            u64::MAX,
            "device removed waiting for marker {value}"
        );
        if completed >= value {
            return;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "timed out waiting for marker {value}"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn finish_constant_copies(host: &Host, list: &HostList, queue: usize) {
    list.close();
    let fence: ID3D12Fence = unsafe { host.device.CreateFence(0, D3D12_FENCE_FLAG_NONE) }.unwrap();
    // SAFETY: the list is closed and the caller holds its resources through the wait.
    unsafe {
        host.queues[queue].ExecuteCommandLists(&[Some(list.list.cast().unwrap())]);
        host.queues[queue].Signal(&fence, 1).unwrap();
    }
    wait_for_marker(&fence, 1);
    unsafe { host.device.GetDeviceRemovedReason() }.unwrap();
}

#[test]
#[ignore = "requires an isolated D3D12 test process with graphics and compute queues"]
fn card_constant_pool_reuses_slabs_after_release_reset_and_drop() {
    let host = host().expect("a D3D12 device with enhanced barriers");
    println!("D3D12 adapter: {}", adapter_name(host));
    let _submission = host.submitted.lock().unwrap_or_else(|e| e.into_inner());
    let source = host.uav_buffer(Pool::Diagnostics, 1 << 20).unwrap();
    let shadow = crate::shadow::Shadow::pieces(source, 0x10000, 1 << 20);
    let copy = |list: &HostList, size| list.card_constants_at(&shadow, 0x10000, size).unwrap();
    let list = host.new_list().unwrap();

    let (small, start) = copy(&list, 255);
    let (same, aligned) = copy(&list, (256 << 10) - 256);
    assert_eq!(same, small);
    assert_eq!((start, aligned), (0, 256));
    let (overflow, overflow_start) = copy(&list, 768 << 10);
    assert!(list.card_constants_at(&shadow, 0x10000, 1).is_none());
    finish_constant_copies(host, &list, crate::queues::GRAPHICS);
    list.release();

    let compute = host.new_list_for(true).unwrap();
    let (reused, start) = copy(&compute, 256);
    assert_eq!(reused, small, "an idle list still owns its constants buffer");
    assert_eq!(start, 0);
    assert_eq!(unsafe { small.GetDesc() }.Width, 256 << 10);
    assert_ne!(overflow, small);
    assert_eq!(overflow_start, 0);
    finish_constant_copies(host, &compute, crate::queues::COMPUTE);
    compute.reset();

    for _ in 0..2 {
        let next = host.new_list().unwrap();
        assert_eq!(copy(&next, 256), (small.clone(), 0));
        finish_constant_copies(host, &next, crate::queues::GRAPHICS);
        // The second iteration takes the slab returned by dropping the first list.
    }
    compute.close();
    if host.messages.is_some() {
        assert_eq!(host.log_messages(), None, "D3D12 debug-layer errors");
        println!("D3D12 debug layer reported no errors");
    }
}

#[test]
#[ignore = "requires an isolated D3D12 test process to measure Bind allocations"]
fn card_constant_pool_limits_spare_vram_after_release() {
    let host = host().expect("a D3D12 device with enhanced barriers");
    let _submission = host.submitted.lock().unwrap_or_else(|e| e.into_inner());
    let source = host.uav_buffer(Pool::Diagnostics, 1 << 20).unwrap();
    let shadow = crate::shadow::Shadow::pieces(source, 0x10000, 1 << 20);
    let bind_bytes = || crate::hostmem::now().pools[Pool::Bind as usize][crate::hostmem::Place::Card as usize];
    let before = bind_bytes();
    let lists: Vec<_> = (0..33)
        .map(|_| {
            let list = host.new_list().unwrap();
            list.card_constants_at(&shadow, 0x10000, 1 << 20).unwrap();
            list.close();
            list
        })
        .collect();
    let active = bind_bytes();
    for list in &lists {
        list.release();
    }
    let spare = bind_bytes();
    assert!(active >= 33 << 20, "test must exceed the spare cap");
    assert!(spare <= before + (32 << 20), "{spare} Bind bytes after release");
    assert!(active - spare >= 1 << 20, "excess slabs still live after release");
}

/// The fed heap's small copies as a frame sends them, by both ways: put up by the copy queue with the graphics queue
/// waiting for it, and scattered on the graphics queue itself. Prints milliseconds from the first call to the graphics
/// queue having come past them, and checks that both leave the same bytes.
#[test]
#[ignore = "requires an isolated D3D12 test process; measures the card"]
fn small_copies_by_the_copy_queue_and_by_scatter() {
    // SAFETY: a test process of its own, before the switch is read.
    unsafe { std::env::set_var("LARP_HEAP_SCATTER", "1") };
    let host = host().expect("a D3D12 device with enhanced barriers");
    println!("D3D12 adapter: {}", adapter_name(host));
    let _submission = host.submitted.lock().unwrap_or_else(|e| e.into_inner());
    const HEAP: u64 = 64 << 20;
    const UP: u64 = 8 << 20;
    let into = [0, 1].map(|_| host.uav_buffer(Pool::Diagnostics, HEAP).unwrap());
    let (from, bytes) = host.upload_buffer(Pool::Upload, UP).unwrap();
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for i in 0..UP as usize / 8 {
        unsafe { bytes.cast::<u64>().add(i).write(next()) };
    }
    let fence: ID3D12Fence = unsafe { host.device.CreateFence(0, D3D12_FENCE_FLAG_NONE) }.unwrap();
    let mut value = 0;
    let mut number = 1_000_000;
    let mut past = |queue: &ID3D12CommandQueue| {
        value += 1;
        unsafe { queue.Signal(&fence, value) }.unwrap();
        while unsafe { fence.GetCompletedValue() } < value {
            std::hint::spin_loop();
        }
    };
    let graphics = &host.queues[crate::queues::GRAPHICS];
    for (n, len) in [(64, 256), (500, 256), (1000, 256), (2500, 256), (2500, 1024), (300, 8192), (40, 65536)] {
        let mut times = [Vec::new(), Vec::new()];
        for round in 0..30 {
            let slot = HEAP / n / 256 * 256;
            let places: Vec<(u64, u64)> =
                (0..n).map(|i| (i * slot + next() % (slot / 2 / 256) * 256, (i * len) % (UP - len) / 256 * 256)).collect();
            for (way, to) in into.iter().enumerate() {
                let copies: Vec<CopyUp<&ID3D12Resource>> = places
                    .iter()
                    .map(|&(at, offset)| CopyUp { class: CopyClass::Heap, to, from: &from, offset, at, len })
                    .collect();
                number += 1;
                let began = std::time::Instant::now();
                if way == 0 {
                    host.copy_send(number, &copies);
                    host.behind_copies(crate::queues::GRAPHICS);
                } else {
                    // Under 64 of them it leaves them to the copy queue, as the caller then does.
                    let scattered = host.heap_scatter_send(number, &copies, None);
                    assert_eq!(scattered, copies.len() >= 64);
                    if !scattered {
                        host.copy_send(number, &copies);
                        host.behind_copies(crate::queues::GRAPHICS);
                    }
                }
                past(graphics);
                if round > 5 {
                    times[way].push(began.elapsed().as_secs_f64() * 1e3);
                }
                FINISHED.store(number, Ordering::Release);
            }
        }
        let [by_copy, by_scatter] = times.map(|mut t| {
            t.sort_by(f64::total_cmp);
            t[t.len() / 2]
        });
        println!("{n} copies of {len} bytes: copy queue {by_copy:.3} ms, scatter {by_scatter:.3} ms");
    }
    // The same bytes by both ways, with places over each other among them.
    let back = host.read_back_buffer(Pool::Diagnostics, 2 * HEAP).unwrap();
    let mut read = std::ptr::null_mut();
    unsafe { back.Map(0, None, Some(&mut read)) }.unwrap();
    let read = read.cast::<u8>();
    let places: Vec<(u64, u64, u64)> =
        (0..2000).map(|_| (next() % (1 << 20) / 4 * 4, next() % (UP - 4096) / 4 * 4, (next() % 1024 + 1) * 4)).collect();
    for (way, to) in into.iter().enumerate() {
        let copies: Vec<CopyUp<&ID3D12Resource>> = places
            .iter()
            .map(|&(at, offset, len)| CopyUp { class: CopyClass::Heap, to, from: &from, offset, at, len })
            .collect();
        number += 1;
        if way == 0 {
            host.copy_send(number, &copies);
            host.behind_copies(crate::queues::GRAPHICS);
        } else {
            assert!(host.heap_scatter_send(number, &copies, None));
        }
    }
    let (_lease, list) = host.small_list().unwrap();
    unsafe {
        for (i, r) in into.iter().enumerate() {
            list.CopyBufferRegion(&back, i as u64 * HEAP, r, 0, HEAP);
        }
        list.Close().unwrap();
        graphics.ExecuteCommandLists(&[Some(list.cast().unwrap())]);
    }
    past(graphics);
    FINISHED.store(number, Ordering::Release);
    let [a, b] = [0, HEAP as usize].map(|at| unsafe { std::slice::from_raw_parts(read.add(at).cast_const(), HEAP as usize) });
    assert!(a[..1 << 20].iter().any(|&b| b != 0));
    let other: Vec<usize> = (0..a.len()).filter(|&i| a[i] != b[i]).take(8).collect();
    assert!(other.is_empty(), "both ways leave the same bytes, but at {other:x?}");

    // A frame's worth: submissions of work sent well ahead of the card, small copies before each.
    let mut frames = [Vec::new(), Vec::new(), Vec::new()];
    for round in 0..40 {
        for way in 0..3 {
            let mut lists = Vec::new();
            let began = std::time::Instant::now();
            for part in 0..6u64 {
                let copies: Vec<CopyUp<&ID3D12Resource>> = (0..420)
                    .map(|i| {
                        let at = (part * 420 + i) * 25_600;
                        CopyUp { class: CopyClass::Heap, to: &into[0], from: &from, offset: at % (UP - 256) / 256 * 256, at, len: 256 }
                    })
                    .collect();
                number += 1;
                match way {
                    0 => {}
                    1 => {
                        host.copy_send(number, &copies);
                        host.behind_copies(crate::queues::GRAPHICS);
                    }
                    _ => assert!(host.heap_scatter_send(number, &copies, None)),
                }
                let (lease, list) = host.small_list().unwrap();
                unsafe {
                    for _ in 0..3 {
                        list.CopyBufferRegion(&into[1], 0, &into[0], HEAP / 2, HEAP / 2);
                        list.CopyBufferRegion(&into[1], HEAP / 2, &into[0], 0, HEAP / 2);
                    }
                    list.Close().unwrap();
                    graphics.ExecuteCommandLists(&[Some(list.cast().unwrap())]);
                }
                lists.push((lease, list));
            }
            past(graphics);
            if round > 5 {
                frames[way].push(began.elapsed().as_secs_f64() * 1e3);
            }
            FINISHED.store(number, Ordering::Release);
        }
    }
    let [bare, by_copy, by_scatter] = frames.map(|mut t| {
        t.sort_by(f64::total_cmp);
        t[t.len() / 2]
    });
    println!("six submissions of work: no copies {bare:.3} ms, copy queue {by_copy:.3} ms, scatter {by_scatter:.3} ms");
    unsafe { host.device.GetDeviceRemovedReason() }.unwrap();
}

/// A lamp's shadow maps keep what shaders wrote to them, though the twin the shaders write has memory only meanwhile.
#[test]
#[ignore = "requires an isolated D3D12 test process with tiled resources"]
fn a_twin_on_shared_pages_keeps_what_was_written() {
    const SIDE: u32 = 512;
    const SLICES: u32 = 3;
    const BYTES: usize = (SIDE * SIDE * 2) as usize;
    const UAV: u32 = 0x8;
    // SAFETY: a test process of its own, before the switch is read.
    unsafe { std::env::set_var("LARP_TWIN_PAGES", "1") };
    let host = host().expect("a D3D12 device with enhanced barriers");
    println!("D3D12 adapter: {}", adapter_name(host));
    let _submission = host.submitted.lock().unwrap_or_else(|e| e.into_inner());
    let held = || crate::sparse::held(crate::sparse::Class::DepthTwins);
    let run = |list: &HostList| {
        list.layouts_submitted();
        crate::sparse::send(host);
        finish_constant_copies(host, list, crate::queues::GRAPHICS);
    };
    let moved = |lamp: crate::object::This, before: u32, after: u32| {
        let list = host.new_list().unwrap();
        crate::barriers::title_transition(&list, lamp as usize, u32::MAX, before, after);
        run(&list);
        list
    };
    // Each slice filled with a pattern of its own, or read back, through a buffer.
    let (up, up_at) = host.upload_buffer(Pool::Upload, BYTES as u64).unwrap();
    let back = host.read_back_buffer(Pool::Diagnostics, BYTES as u64).unwrap();
    let mut back_at = std::ptr::null_mut();
    unsafe { back.Map(0, None, Some(&mut back_at)) }.unwrap();
    let place = |buffer: &ID3D12Resource| D3D12_TEXTURE_COPY_LOCATION {
        pResource: unsafe { std::mem::transmute_copy(buffer) },
        Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
            PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                Offset: 0,
                Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                    Format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R16_TYPELESS,
                    Width: SIDE,
                    Height: SIDE,
                    Depth: 1,
                    RowPitch: SIDE * 2,
                },
            },
        },
    };
    let slice = |texture: &ID3D12Resource, n: u32| D3D12_TEXTURE_COPY_LOCATION {
        pResource: unsafe { std::mem::transmute_copy(texture) },
        Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: n },
    };
    let pattern = |seed: u32, n: u32, i: usize| ((i as u32).wrapping_mul(2_654_435_761).wrapping_add(seed * 7 + n * 13_001) >> 16) as u16;
    let around = |texture: &ID3D12Resource, rest: D3D12_RESOURCE_STATES, wanted: D3D12_RESOURCE_STATES, copy: &dyn Fn(&ID3D12GraphicsCommandList)| {
        let list = host.new_list().unwrap();
        unsafe {
            list.list.ResourceBarrier(&[transition(texture, rest, wanted)]);
            copy(&list.list);
            list.list.ResourceBarrier(&[transition(texture, wanted, rest)]);
        }
        finish_constant_copies(host, &list, crate::queues::GRAPHICS);
    };
    let fill = |texture: &ID3D12Resource, seed: u32| {
        for n in 0..SLICES {
            for i in 0..BYTES / 2 {
                unsafe { up_at.cast::<u16>().add(i).write(pattern(seed, n, i)) };
            }
            around(texture, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_COPY_DEST, &|list| unsafe {
                list.CopyTextureRegion(&slice(texture, n), 0, 0, 0, &place(&up), None);
            });
        }
    };
    let holds = |texture: &ID3D12Resource, rest, seed: u32| {
        (0..SLICES).all(|n| {
            around(texture, rest, D3D12_RESOURCE_STATE_COPY_SOURCE, &|list| unsafe {
                list.CopyTextureRegion(&place(&back), 0, 0, 0, &slice(texture, n), None);
            });
            let read = unsafe { std::slice::from_raw_parts(back_at.cast_const().cast::<u16>(), BYTES / 2) };
            read.iter().enumerate().all(|(i, &v)| v == pattern(seed, n, i))
        })
    };
    let idle = || {
        crate::twinpages::give_back_all();
        std::thread::sleep(Duration::from_millis(2_200));
        run(&host.new_list().unwrap());
    };
    let lamps = [1u32, 2].map(|seed| {
        let lamp = crate::resource::lamp_for_a_test([SIDE, SIDE, SLICES]);
        let (depth, twin) = crate::resource::host_side(lamp).expect("a host texture");
        let twin = twin.expect("a twin");
        assert!(twin.pages().is_some(), "the twin has no memory of its own");
        (seed, lamp, depth.texture.clone(), twin.colour.texture.clone())
    });
    assert_eq!(held(), 0, "nothing before the title writes");
    const EACH: u64 = (SIDE * SIDE * 2 * SLICES) as u64;
    for (seed, lamp, _, twin) in &lamps {
        drop(moved(*lamp, 0, UAV));
        fill(twin, *seed);
        assert!(holds(twin, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, *seed));
    }
    assert_eq!(held(), 2 * EACH);
    idle();
    assert_eq!(held(), 2 * EACH, "for as long as the title may write");
    for (_, lamp, ..) in &lamps {
        drop(moved(*lamp, UAV, 0));
    }
    assert_eq!(held(), 2 * EACH, "the title may come back soon");
    idle();
    assert_eq!(held(), 0, "the memory is free");
    for (seed, _, depth, _) in &lamps {
        assert!(holds(depth, D3D12_RESOURCE_STATE_COMMON, *seed), "the shadow map has what was written");
    }
    // The other way round, so that they lie elsewhere than before.
    for (_, lamp, ..) in lamps.iter().rev() {
        drop(moved(*lamp, 0, UAV));
    }
    for (seed, _, _, twin) in &lamps {
        assert!(holds(twin, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, *seed), "given back what it held");
    }
    fill(&lamps[0].3, 9);
    for (_, lamp, ..) in &lamps {
        drop(moved(*lamp, UAV, 0));
    }
    assert!(holds(&lamps[0].2, D3D12_RESOURCE_STATE_COMMON, 9) && holds(&lamps[1].2, D3D12_RESOURCE_STATE_COMMON, 2));
    unsafe { host.device.GetDeviceRemovedReason() }.unwrap();
    println!("twins on shared pages: {:?}", crate::twinpages::figures());
}
