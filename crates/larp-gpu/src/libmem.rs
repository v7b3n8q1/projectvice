//! The card memory AMD's and Intel's libraries take for themselves, in the layer's account.
//!
//! The upscaler (`crate::fsr`, `crate::xess`) and the frame generator (`crate::fsrfg`, `crate::xefg`) make their
//! textures and buffers on our device by themselves: some hundreds of megabytes read and written every frame, in no
//! pool of [`crate::hostmem`] and seen by no pass of [`crate::vramprobe`]. When the system moves some of it off a full
//! card, the picture stays slow and the repair had nothing to bring back.
//!
//! So the device's calls that make memory are looked at: a call that came out of one of those libraries
//! ([`owner`], by the module of its return address) is counted and told to the probe. The call itself is the
//! device's own, untouched; every other caller costs one short walk of the stack at each heap or committed resource.
//!
//! What the upscaler holds is brought back with the rest (its work is in the title's lists, on queues the repair waits
//! for). What the frame generator holds is only looked at: it has queues of its own.
//!
//! On a Radeon only; `LARP_LIBRARY_MEMORY=0` leaves the device alone.

use std::ffi::c_void;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT;
use windows::core::{GUID, HRESULT, Interface};
use windows_sys::Win32::System::Memory::{PAGE_READWRITE, VirtualProtect};

use crate::hostmem::Pool;

type Table = ID3D12Device10_Vtbl;

/// Frames of the stack looked at: this module's own (one or two, as the compiler lays them out), then the caller's.
const DEPTH: usize = 4;

/// The libraries whose memory is counted, by file name in lower case, and the pool it goes into.
fn pool_of(file: &str) -> Option<Pool> {
    match file {
        // (`amdxcffx64.dll`: the driver's own FSR 4, which AMD's upscaler library hands over to where it is newer.)
        "amd_fidelityfx_upscaler_dx12.dll" | "amdxcffx64.dll" | "libxess.dll" => Some(Pool::Upscaler),
        "amd_fidelityfx_framegeneration_dx12.dll" | "libxess_fg.dll" | "libxell.dll" => Some(Pool::FrameGen),
        _ => None,
    }
}

/// `path`'s file name in lower case.
fn file_name(path: &str) -> String {
    path.rsplit(['\\', '/']).next().unwrap_or(path).to_ascii_lowercase()
}

/// The address `at` lies in: the module's base (0: in none).
fn module_of(at: usize) -> usize {
    use windows_sys::Win32::System::LibraryLoader::{
        GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, GetModuleHandleExW,
    };
    let mut module = std::ptr::null_mut();
    // SAFETY: looks up the module holding the address, takes no reference.
    let found = unsafe {
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            at as *const u16,
            &mut module,
        )
    };
    if found == 0 { 0 } else { module as usize }
}

/// The library the module at `base` is, asked of the system once a module.
fn library(base: usize) -> Option<Pool> {
    static SEEN: Mutex<Vec<(usize, Option<Pool>)>> = Mutex::new(Vec::new());
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(&(_, pool)) = seen.iter().find(|s| s.0 == base) {
        return pool;
    }
    let mut path = [0u16; 520];
    // SAFETY: a loaded module (its code just called us); the buffer's length is passed.
    let len = unsafe {
        windows_sys::Win32::System::LibraryLoader::GetModuleFileNameW(base as _, path.as_mut_ptr(), path.len() as u32)
    };
    let pool = pool_of(&file_name(&String::from_utf16_lossy(&path[..len as usize])));
    seen.push((base, pool));
    pool
}

/// The pool of the library that called the device, by the first frame of the stack outside our own program.
fn owner() -> Option<Pool> {
    use windows_sys::Win32::System::Diagnostics::Debug::RtlCaptureStackBackTrace;
    static OURS: OnceLock<usize> = OnceLock::new();
    let ours = *OURS.get_or_init(|| module_of(owner as *const () as usize));
    let mut frames = [std::ptr::null_mut(); DEPTH];
    // SAFETY: room for the frames asked for.
    let n = unsafe { RtlCaptureStackBackTrace(0, DEPTH as u32, frames.as_mut_ptr(), std::ptr::null_mut()) };
    frames[..usize::from(n)].iter().map(|&f| module_of(f as usize)).find(|&m| m != ours).and_then(library)
}

/// The device's own methods: a copy of its table from before ours went in (0: none yet).
static ORIGINAL: AtomicUsize = AtomicUsize::new(0);

/// Megabytes told of so far, in bytes: the upscaler's and the frame generator's.
static TOLD: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

fn original() -> &'static Table {
    // SAFETY: set once before the entries below are in the table, to a copy never freed.
    unsafe { &*(ORIGINAL.load(Relaxed) as *const Table) }
}

fn count(pool: Pool, bytes: u64, what: &str) {
    let told = TOLD[usize::from(matches!(pool, Pool::FrameGen))].fetch_add(bytes, Relaxed) + bytes;
    tracing::debug!(pool = pool.name(), what, mb = bytes as f64 / 1048576.0, all_mb = told >> 20, "library memory");
}

/// A committed resource a call made, at `out` as the interface `iid`.
unsafe fn made(result: HRESULT, heap: *const D3D12_HEAP_PROPERTIES, iid: *const GUID, out: *mut *mut c_void) {
    if result.is_err() || out.is_null() || heap.is_null() {
        return;
    }
    let Some(pool) = owner() else { return };
    // SAFETY: by the call's contract `out` holds a live object of `iid`; borrowed, its reference stays the caller's.
    unsafe {
        if (*out).is_null() || iid.is_null() {
            return;
        }
        let Some(unknown) = windows::core::IUnknown::from_raw_borrowed(&*out) else { return };
        let Ok(resource) = unknown.cast::<ID3D12Resource>() else { return };
        crate::hostmem::committed(pool, &*heap, &resource);
        let bytes = if crate::hostmem::place_of(&*heap) == crate::hostmem::Place::Card {
            crate::hostmem::bytes_of(&resource).unwrap_or(0)
        } else {
            0
        };
        count(pool, bytes, "resource");
    }
}

/// A heap a call made, at `out`.
unsafe fn made_heap(result: HRESULT, out: *mut *mut c_void) {
    if result.is_err() || out.is_null() {
        return;
    }
    let Some(pool) = owner() else { return };
    // SAFETY: as above.
    unsafe {
        if (*out).is_null() {
            return;
        }
        let Some(unknown) = windows::core::IUnknown::from_raw_borrowed(&*out) else { return };
        let Ok(heap) = unknown.cast::<ID3D12Heap>() else { return };
        crate::hostmem::heap(pool, &heap);
        count(pool, heap.GetDesc().SizeInBytes, "heap");
    }
}

unsafe extern "system" fn committed(
    this: *mut c_void,
    heap: *const D3D12_HEAP_PROPERTIES,
    flags: D3D12_HEAP_FLAGS,
    desc: *const D3D12_RESOURCE_DESC,
    state: D3D12_RESOURCE_STATES,
    clear: *const D3D12_CLEAR_VALUE,
    iid: *const GUID,
    out: *mut *mut c_void,
) -> HRESULT {
    // SAFETY: the caller's own call, passed on whole.
    unsafe {
        let device = &original().base__.base__.base__.base__.base__.base__.base__.base__.base__.base__;
        let result = (device.CreateCommittedResource)(this, heap, flags, desc, state, clear, iid, out);
        made(result, heap, iid, out);
        result
    }
}

unsafe extern "system" fn heap(
    this: *mut c_void,
    desc: *const D3D12_HEAP_DESC,
    iid: *const GUID,
    out: *mut *mut c_void,
) -> HRESULT {
    // SAFETY: as above.
    unsafe {
        let device = &original().base__.base__.base__.base__.base__.base__.base__.base__.base__.base__;
        let result = (device.CreateHeap)(this, desc, iid, out);
        made_heap(result, out);
        result
    }
}

unsafe extern "system" fn committed1(
    this: *mut c_void,
    heap: *const D3D12_HEAP_PROPERTIES,
    flags: D3D12_HEAP_FLAGS,
    desc: *const D3D12_RESOURCE_DESC,
    state: D3D12_RESOURCE_STATES,
    clear: *const D3D12_CLEAR_VALUE,
    session: *mut c_void,
    iid: *const GUID,
    out: *mut *mut c_void,
) -> HRESULT {
    // SAFETY: as above.
    unsafe {
        let device = &original().base__.base__.base__.base__.base__.base__;
        let result = (device.CreateCommittedResource1)(this, heap, flags, desc, state, clear, session, iid, out);
        made(result, heap, iid, out);
        result
    }
}

unsafe extern "system" fn heap1(
    this: *mut c_void,
    desc: *const D3D12_HEAP_DESC,
    session: *mut c_void,
    iid: *const GUID,
    out: *mut *mut c_void,
) -> HRESULT {
    // SAFETY: as above.
    unsafe {
        let device = &original().base__.base__.base__.base__.base__.base__;
        let result = (device.CreateHeap1)(this, desc, session, iid, out);
        made_heap(result, out);
        result
    }
}

unsafe extern "system" fn committed2(
    this: *mut c_void,
    heap: *const D3D12_HEAP_PROPERTIES,
    flags: D3D12_HEAP_FLAGS,
    desc: *const D3D12_RESOURCE_DESC1,
    state: D3D12_RESOURCE_STATES,
    clear: *const D3D12_CLEAR_VALUE,
    session: *mut c_void,
    iid: *const GUID,
    out: *mut *mut c_void,
) -> HRESULT {
    // SAFETY: as above.
    unsafe {
        let device = &original().base__.base__;
        let result = (device.CreateCommittedResource2)(this, heap, flags, desc, state, clear, session, iid, out);
        made(result, heap, iid, out);
        result
    }
}

unsafe extern "system" fn committed3(
    this: *mut c_void,
    heap: *const D3D12_HEAP_PROPERTIES,
    flags: D3D12_HEAP_FLAGS,
    desc: *const D3D12_RESOURCE_DESC1,
    layout: D3D12_BARRIER_LAYOUT,
    clear: *const D3D12_CLEAR_VALUE,
    session: *mut c_void,
    formats: u32,
    castable: *const DXGI_FORMAT,
    iid: *const GUID,
    out: *mut *mut c_void,
) -> HRESULT {
    // SAFETY: as above.
    unsafe {
        let result =
            (original().CreateCommittedResource3)(this, heap, flags, desc, layout, clear, session, formats, castable, iid, out);
        made(result, heap, iid, out);
        result
    }
}

fn wanted(asked: Option<&str>, amd: bool) -> bool {
    amd && !asked.is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no"))
}

/// Puts the calls above into the device's table. Once, before any of the libraries is loaded.
pub(crate) fn watch(device: &ID3D12Device) {
    if !wanted(std::env::var("LARP_LIBRARY_MEMORY").ok().as_deref(), larp_shader::emit::host_is_amd()) {
        return;
    }
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        // The table must be the newest interface's too, or the entries past the first interface are not there.
        if device.cast::<ID3D12Device10>().map(|d| d.as_raw() != device.as_raw()).unwrap_or(true) {
            tracing::info!("library memory: the device's newest interface is another object; not counted");
            return;
        }
        // SAFETY: an interface pointer points at its method table's address.
        let table = unsafe { *(device.as_raw() as *const usize) };
        // SAFETY: the table holds the newest interface's methods (checked above); it is read, made writable, and the
        // entries replaced one pointer at a time, each by a function of the entry's own type.
        unsafe {
            let copy: &'static mut std::mem::MaybeUninit<Table> = Box::leak(Box::new(std::mem::MaybeUninit::uninit()));
            std::ptr::copy_nonoverlapping(table as *const Table, copy.as_mut_ptr(), 1);
            ORIGINAL.store(copy.as_ptr() as usize, std::sync::atomic::Ordering::SeqCst);
            let mut old = 0;
            if VirtualProtect(table as *const c_void, size_of::<Table>(), PAGE_READWRITE, &mut old) == 0 {
                tracing::info!("library memory: the device's table cannot be written; not counted");
                return;
            }
            let d10 = &mut *(table as *mut Table);
            d10.CreateCommittedResource3 = committed3;
            let d8 = &mut d10.base__.base__;
            d8.CreateCommittedResource2 = committed2;
            let d4 = &mut d8.base__.base__.base__.base__;
            d4.CreateCommittedResource1 = committed1;
            d4.CreateHeap1 = heap1;
            let d0 = &mut d4.base__.base__.base__.base__;
            d0.CreateCommittedResource = committed;
            d0.CreateHeap = heap;
            VirtualProtect(table as *const c_void, size_of::<Table>(), old, &mut old);
        }
        tracing::info!("library memory: what the upscaler and the frame generator take of the card is counted");
    });
}

/// Card memory the libraries were seen to take since the start, in MB: the upscaler's, the frame generator's.
pub(crate) fn taken_mb() -> [u64; 2] {
    TOLD.each_ref().map(|t| t.load(Relaxed) >> 20)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn libraries_are_told_by_their_file() {
        let of = |p| pool_of(&file_name(p));
        assert_eq!(of(r"C:\Games\ProjectVice\fsr\amd_fidelityfx_upscaler_dx12.dll"), Some(Pool::Upscaler));
        assert_eq!(of(r"C:\Windows\System32\DriverStore\FileRepository\u0.inf\B1\amdxcffx64.DLL"), Some(Pool::Upscaler));
        assert_eq!(of(r"C:\Games\ProjectVice\xess\libxess_fg.dll"), Some(Pool::FrameGen));
        assert_eq!(of(r"C:\Windows\System32\d3d12.dll"), None);
        assert_eq!(of(""), None);
    }

    #[test]
    fn a_radeon_only_and_not_where_it_is_switched_off() {
        assert!(wanted(None, true) && wanted(Some("1"), true));
        assert!(!wanted(Some("0"), true) && !wanted(Some(" off "), true) && !wanted(Some("1"), false));
    }

    #[test]
    fn our_own_calls_are_nobodys() {
        assert_eq!(owner(), None);
    }

    /// The hooked device still makes heaps and resources, by each call, and counts none of ours.
    #[test]
    #[ignore = "requires an isolated D3D12 test process"]
    fn the_device_works_as_before() {
        let host = crate::host::host().expect("a D3D12 device");
        assert_ne!(ORIGINAL.load(Relaxed), 0, "the device's table was not taken");
        let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Width: 1 << 20,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            SampleDesc: windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            ..Default::default()
        };
        let mut one: Option<ID3D12Resource> = None;
        let mut two: Option<ID3D12Resource> = None;
        let mut whole: Option<ID3D12Heap> = None;
        // SAFETY: plain creations on a live device.
        unsafe {
            host.device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_COMMON, None, &mut one).unwrap();
            let d4: ID3D12Device4 = host.device.cast().unwrap();
            d4.CreateCommittedResource1(&heap, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_COMMON, None, None, &mut two).unwrap();
            host.device
                .CreateHeap(&D3D12_HEAP_DESC { SizeInBytes: 1 << 20, Properties: heap, ..Default::default() }, &mut whole)
                .unwrap();
            assert_eq!(one.unwrap().GetDesc().Width, 1 << 20);
            assert_eq!(two.unwrap().GetDesc().Width, 1 << 20);
            assert_eq!(whole.unwrap().GetDesc().SizeInBytes, 1 << 20);
        }
        assert_eq!(taken_mb(), [0, 0]);
    }
}
