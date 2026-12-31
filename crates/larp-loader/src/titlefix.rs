//! Faults of the title's own code (build 1.0.2.1), corrected before any of it runs.
//!
//! Each of the fixes below is a file of its own and says what goes wrong. They are PengVIn's (0.3.3, 868b0c8,
//! GPL-3.0-or-later), taken over with their bytes and places as they are; this file is ours and gives them on Windows
//! what they ask of PengVIn's Linux loader: near memory for a few instructions, and writes into the title's code.
//! (`freed_too_soon` is CLANCY's, by way of WingVIn; `frame_stall` and `ray_room` are Darner's, the latter by way of
//! Tequila.)
//!
//! A fix compares every byte it counts on first and leaves the title alone when one differs, so another build, or a
//! hook of ours that got there first, costs the fix and nothing else. `LARP_TITLE_FIXES=0` leaves all of them out,
//! `LARP_TITLE_FIXES=-scene_pool,-event_pool` those named.
//!
//! Not taken: `constant_heap` (what it hands out must lie in the title's graphics regions, which this engine keeps in
//! buffers of its own; only how full the heap is gets logged here), and `main_heap` (512 MB more memory).

use std::time::Duration;

mod async_job_pool;
mod ccd_pair_lookup;
mod entity_components;
mod entity_lookup;
mod event_pool;
mod fog;
mod frame_stall;
mod freed_too_soon;
mod job_workers;
mod leg_ik_bound;
mod ray_room;
mod scene_pool;
mod script_shutdown_gc;
mod secmo_colliders;
mod skeleton_bone_lookup;
mod task_delete_sync;
mod world_clear_sync;

use crate::parachute_guard::TITLE_HASH;

/// Bytes of the title's at one place, by which a fix knows its code.
pub(crate) struct Site {
    pub at: usize,
    pub what: &'static str,
    pub bytes: &'static [u8],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Patched {
    Done,
    Differs,
    Failed(&'static str),
}

/// # Safety
/// The image of `size` bytes at `base` is mapped.
pub(crate) unsafe fn matches(base: usize, size: usize, site: &Site) -> Patched {
    if site.at.checked_add(site.bytes.len()).is_none_or(|end| end > size) {
        return Patched::Failed("outside the image");
    }
    // SAFETY: inside the mapped image (checked above).
    let there = unsafe { std::slice::from_raw_parts((base + site.at) as *const u8, site.bytes.len()) };
    if there == site.bytes { Patched::Done } else { Patched::Differs }
}

/// # Safety
/// As [`matches`], and no thread runs the image's code yet.
pub(crate) unsafe fn write(base: usize, size: usize, site: &Site, code: &[u8]) -> Patched {
    if code.len() > site.bytes.len() {
        return Patched::Failed("replacement longer than the bytes compared");
    }
    // SAFETY: the caller's promise.
    match unsafe { matches(base, size, site) } {
        // SAFETY: as above, checked to be inside the image.
        Patched::Done if unsafe { mem::put(base + site.at, code) } => Patched::Done,
        Patched::Done => Patched::Failed("the system would not make it writable"),
        other => other,
    }
}

/// Memory, as the fixes ask for it.
pub(crate) mod mem {
    use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_EXECUTE_READWRITE, PAGE_READWRITE, VirtualAlloc, VirtualFree, VirtualProtect,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    /// Writes `code` over mapped code and gives its pages their protection back. False: nothing was written.
    ///
    /// # Safety
    /// `at` is mapped for `code.len()` bytes and no thread runs them.
    pub(crate) unsafe fn put(at: usize, code: &[u8]) -> bool {
        let mut before = 0u32;
        // SAFETY: the caller's promise; the write stays inside the range made writable.
        unsafe {
            if VirtualProtect(at as *const _, code.len(), PAGE_EXECUTE_READWRITE, &mut before) == 0 {
                return false;
            }
            std::ptr::copy_nonoverlapping(code.as_ptr(), at as *mut u8, code.len());
            VirtualProtect(at as *const _, code.len(), before, &mut before);
            FlushInstructionCache(GetCurrentProcess(), at as *const _, code.len());
        }
        true
    }

    /// `len` zeroed bytes of ours that start between `lowest` and `highest`, on a multiple of `align`.
    pub(crate) fn within(lowest: usize, highest: usize, align: usize, len: usize) -> Option<usize> {
        (lowest..=highest).step_by(align).find_map(|at| {
            // SAFETY: a fresh allocation at a free address, or null.
            let got = unsafe { VirtualAlloc(at as *const _, len, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE) };
            (!got.is_null()).then_some(got as usize)
        })
    }

    /// Gives back what [`within`] gave, which nothing names any more.
    pub(crate) fn release(at: usize) {
        // SAFETY: the start of an allocation of [`within`]'s, by its only caller.
        unsafe { VirtualFree(at as *mut _, 0, MEM_RELEASE) };
    }

    #[cfg(test)]
    pub(crate) use testing::{Access, Mapping, code};

    #[cfg(test)]
    mod testing {
        use std::ops::{Deref, DerefMut, Range};

        use windows_sys::Win32::System::Memory::{
            MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_EXECUTE_READ, PAGE_READWRITE, VirtualAlloc, VirtualFree,
            VirtualProtect,
        };

        #[derive(Clone, Copy)]
        pub(crate) enum Access {
            ReadWrite,
            ReadExecute,
        }

        impl Access {
            fn flag(self) -> u32 {
                match self {
                    Access::ReadWrite => PAGE_READWRITE,
                    Access::ReadExecute => PAGE_EXECUTE_READ,
                }
            }
        }

        /// Pages of a test's own.
        pub(crate) struct Mapping(*mut u8, usize);

        impl Mapping {
            pub(crate) fn anonymous(len: usize, access: Access) -> Option<Self> {
                // SAFETY: a fresh allocation, or null.
                let at = unsafe { VirtualAlloc(std::ptr::null(), len, MEM_COMMIT | MEM_RESERVE, access.flag()) };
                (!at.is_null()).then(|| Mapping(at.cast(), len))
            }

            pub(crate) fn protect(&mut self, part: Range<usize>, access: Access) -> Option<()> {
                assert!(part.end <= self.1);
                let mut before = 0;
                // SAFETY: inside our own pages.
                let done = unsafe { VirtualProtect(self.0.add(part.start).cast(), part.len(), access.flag(), &mut before) };
                (done != 0).then_some(())
            }

            pub(crate) fn as_ptr(&self) -> *const u8 {
                self.0
            }

            pub(crate) fn addr(&self) -> usize {
                self.0 as usize
            }

            pub(crate) fn as_mut_slice(&mut self) -> Option<&mut [u8]> {
                Some(self)
            }
        }

        impl Deref for Mapping {
            type Target = [u8];
            fn deref(&self) -> &[u8] {
                // SAFETY: our own pages, readable with either access.
                unsafe { std::slice::from_raw_parts(self.0, self.1) }
            }
        }

        impl DerefMut for Mapping {
            fn deref_mut(&mut self) -> &mut [u8] {
                // SAFETY: our own pages, written by the tests only while they are writable.
                unsafe { std::slice::from_raw_parts_mut(self.0, self.1) }
            }
        }

        impl Drop for Mapping {
            fn drop(&mut self) {
                // SAFETY: allocated by `anonymous`.
                unsafe { VirtualFree(self.0.cast(), 0, MEM_RELEASE) };
            }
        }

        pub(crate) fn code(bytes: &[u8]) -> Option<Mapping> {
            let mut map = Mapping::anonymous(bytes.len(), Access::ReadWrite)?;
            map[..bytes.len()].copy_from_slice(bytes);
            map.protect(0..bytes.len(), Access::ReadExecute)?;
            Some(map)
        }
    }
}

/// Memory for a few instructions within reach of a 32-bit jump of the title's code.
pub(crate) mod near {
    use std::sync::Mutex;

    use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READ, VirtualProtect};

    /// One allocation of the system's.
    const BLOCK: usize = 0x1_0000;
    /// As far as a block may lie to serve a place, well inside the 2 GiB a displacement spans.
    const REACH: usize = 0x6000_0000;
    static BLOCKS: Mutex<Vec<(usize, usize)>> = Mutex::new(Vec::new());

    /// `jmp [rip+0]` and the address: no register is touched.
    pub(crate) fn absolute_jump(to: usize) -> [u8; 14] {
        let mut code = [0xff, 0x25, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        code[6..].copy_from_slice(&(to as u64).to_le_bytes());
        code
    }

    /// The displacement of a five-byte jump or call at `at` to `to`, if it reaches.
    pub(crate) fn displacement(at: usize, to: usize) -> Option<i32> {
        i32::try_from(to as i64 - (at as i64 + 5)).ok()
    }

    /// Puts `code` near `at`, for good; where it lies.
    pub(crate) fn place(at: usize, code: &[u8]) -> Option<usize> {
        let len = code.len().next_multiple_of(16);
        if len > BLOCK {
            return None;
        }
        let mut blocks = BLOCKS.lock().unwrap_or_else(|e| e.into_inner());
        let serves = |&(block, used): &(usize, usize)| block.abs_diff(at) <= REACH && used + len <= BLOCK;
        let index = match blocks.iter().position(serves) {
            Some(index) => index,
            None => {
                let block = crate::tls::near_block(at, 0, BLOCK).ok()? as usize;
                // Traps wherever no code of ours is. SAFETY: a fresh block of ours, writable.
                unsafe {
                    std::ptr::write_bytes(block as *mut u8, 0xcc, BLOCK);
                    let mut before = 0;
                    if VirtualProtect(block as *const _, BLOCK, PAGE_EXECUTE_READ, &mut before) == 0 {
                        return None;
                    }
                }
                blocks.push((block, 0));
                blocks.len() - 1
            }
        };
        let (block, used) = blocks[index];
        let to = block + used;
        // SAFETY: a part of our block that nothing has been told of yet.
        if displacement(at, to).is_none() || !unsafe { super::mem::put(to, code) } {
            return None;
        }
        blocks[index].1 = used + len;
        Some(to)
    }
}

/// Jumps and calls written over the title's instructions.
pub(crate) mod detour {
    use super::{mem, near};

    /// Why a write did not go in, and whether its bytes did all the same (here they never do).
    #[derive(Debug, Clone, Copy)]
    pub struct Refused {
        pub written: bool,
    }

    #[derive(Debug, thiserror::Error)]
    pub enum DetourError {
        #[error("{0} bytes is not a length that can be written over")]
        Length(usize),
        #[error("the code at {0:#x} is not the code the fix was written for")]
        OtherCode(usize),
        #[error("no memory within reach of {0:#x}")]
        NoRoom(usize),
        #[error("the code at {0:#x} cannot be written")]
        Write(usize, Refused),
    }

    /// # Safety
    /// `target` is mapped code whose bytes `old` are whole instructions, `new` may stand there, nothing runs them.
    pub unsafe fn patch(target: usize, old: &[u8], new: &[u8]) -> Result<(), DetourError> {
        if old.is_empty() || new.len() != old.len() {
            return Err(DetourError::Length(new.len()));
        }
        // SAFETY: mapped code, by contract.
        if unsafe { std::slice::from_raw_parts(target as *const u8, old.len()) } != old {
            return Err(DetourError::OtherCode(target));
        }
        // SAFETY: the same.
        unsafe { restore_bytes(target, new) }
    }

    /// # Safety
    /// `target` is mapped code of that length and nothing runs it.
    pub unsafe fn restore_bytes(target: usize, original: &[u8]) -> Result<(), DetourError> {
        // SAFETY: the caller's promise.
        if unsafe { mem::put(target, original) } { Ok(()) } else { Err(DetourError::Write(target, Refused { written: false })) }
    }

    /// The call at `target` (`old`: `E8` and a displacement) goes to `hook`.
    ///
    /// # Safety
    /// As [`patch`]; `hook` has the signature of what was called there.
    pub unsafe fn call_site(target: usize, old: &[u8; 5], hook: usize) -> Result<(), DetourError> {
        if old[0] != 0xe8 {
            return Err(DetourError::OtherCode(target));
        }
        // SAFETY: the caller's promise.
        unsafe { over(target, old, &near::absolute_jump(hook), 0xe8, 0x90) }
    }

    /// A call to `stub`, which returns, over `old`; what is left of `old` does nothing.
    ///
    /// # Safety
    /// As [`patch`]; no branch enters `old` but at its start, and `stub` does what `old` did.
    pub unsafe fn call_stub(target: usize, old: &[u8], stub: &[u8]) -> Result<(), DetourError> {
        // SAFETY: the caller's promise.
        unsafe { over(target, old, stub, 0xe8, 0x90) }
    }

    /// A jump to `stub`, which goes on elsewhere, over `old`; what is left of `old` traps.
    ///
    /// # Safety
    /// As [`call_stub`].
    pub unsafe fn jump_stub(target: usize, old: &[u8], stub: &[u8]) -> Result<(), DetourError> {
        // SAFETY: the caller's promise.
        unsafe { over(target, old, stub, 0xe9, 0xcc) }
    }

    unsafe fn over(target: usize, old: &[u8], stub: &[u8], opcode: u8, fill: u8) -> Result<(), DetourError> {
        if old.len() < 5 || stub.is_empty() {
            return Err(DetourError::Length(old.len()));
        }
        // SAFETY: mapped code, by contract.
        if unsafe { std::slice::from_raw_parts(target as *const u8, old.len()) } != old {
            return Err(DetourError::OtherCode(target));
        }
        let to = near::place(target, stub).ok_or(DetourError::NoRoom(target))?;
        let mut new = vec![fill; old.len()];
        new[0] = opcode;
        new[1..5].copy_from_slice(&near::displacement(target, to).ok_or(DetourError::NoRoom(target))?.to_le_bytes());
        // SAFETY: the caller's promise.
        unsafe { patch(target, old, &new) }
    }
}

/// Several places of the title's changed together, or none of them.
pub(crate) mod replace {
    use super::{mem, near};

    /// A function replaced whole.
    #[derive(Debug, Clone, Copy)]
    pub struct Entry<'a> {
        pub name: &'a str,
        pub at: usize,
        pub expected: &'a [u8],
        pub with: usize,
    }

    /// A direct call that goes elsewhere.
    #[derive(Debug, Clone, Copy)]
    pub struct Call<'a> {
        pub name: &'a str,
        pub at: usize,
        pub expected: [u8; 5],
        pub with: usize,
    }

    #[derive(Debug, thiserror::Error)]
    pub enum ReplaceError {
        #[error("{0}: not a function's start of five bytes or more, or not a direct call")]
        Shape(String),
        #[error("{0} at {1:#x} is not the code the fix was written for")]
        OtherCode(String, usize),
        #[error("{0} at {1:#x}: no memory within reach")]
        NoRoom(String, usize),
        #[error("{0} at {1:#x} cannot be written; what was written before it was put back")]
        Write(String, usize),
        #[error("{name} at {at:#x} cannot be written, nor what was written before it put back")]
        NotPutBack { name: String, at: usize },
    }

    /// # Safety
    /// Each place is mapped for its expected bytes.
    pub unsafe fn check_all(entries: &[Entry], calls: &[Call]) -> Result<(), ReplaceError> {
        let all = entries.iter().map(|e| (e.name, e.at, e.expected, e.expected.len() >= 5));
        for (name, at, expected, shape) in all.chain(calls.iter().map(|c| (c.name, c.at, &c.expected[..], c.expected[0] == 0xe8))) {
            if !shape {
                return Err(ReplaceError::Shape(name.to_owned()));
            }
            // SAFETY: the caller's promise.
            if unsafe { std::slice::from_raw_parts(at as *const u8, expected.len()) } != expected {
                return Err(ReplaceError::OtherCode(name.to_owned(), at));
            }
        }
        Ok(())
    }

    /// # Safety
    /// As [`check_all`]; nothing runs those bytes yet, no branch enters them but at their start, and each `with` does
    /// what the function it stands for did and has its signature.
    pub unsafe fn replace_all(entries: &[Entry], calls: &[Call]) -> Result<(), ReplaceError> {
        // SAFETY: the caller's promise.
        unsafe { check_all(entries, calls) }?;
        let mut changes = Vec::with_capacity(entries.len() + calls.len());
        let all = entries.iter().map(|e| (e.name, e.at, e.expected.len(), e.with, 0xe9u8));
        for (name, at, len, with, opcode) in all.chain(calls.iter().map(|c| (c.name, c.at, 5, c.with, 0xe8))) {
            let to = near::place(at, &near::absolute_jump(with));
            let Some(rel) = to.and_then(|to| near::displacement(at, to)) else {
                return Err(ReplaceError::NoRoom(name.to_owned(), at));
            };
            let mut code = vec![0xcc; len];
            code[0] = opcode;
            code[1..5].copy_from_slice(&rel.to_le_bytes());
            changes.push((name, at, code));
        }
        // SAFETY: the caller's promise.
        unsafe { put_all(changes.iter().map(|(name, at, code)| (*name, *at, code.as_slice()))) }
    }

    /// # Safety
    /// As [`replace_all`], for one function.
    pub unsafe fn replace(name: &str, at: usize, expected: &[u8], with: usize) -> Result<(), ReplaceError> {
        // SAFETY: the caller's promise.
        unsafe { replace_all(&[Entry { name, at, expected, with }], &[]) }
    }

    /// Writes all the changes, whose places the caller has compared.
    ///
    /// # Safety
    /// Each place is mapped for the bytes written there and nothing runs them yet.
    pub unsafe fn patch_group<'a>(name: &str, changes: impl IntoIterator<Item = (usize, &'a [u8])>) -> Result<(), ReplaceError> {
        // SAFETY: the caller's promise.
        unsafe { put_all(changes.into_iter().map(|(at, code)| (name, at, code))) }
    }

    unsafe fn put_all<'a>(changes: impl Iterator<Item = (&'a str, usize, &'a [u8])>) -> Result<(), ReplaceError> {
        let mut before: Vec<(usize, Vec<u8>)> = Vec::new();
        for (name, at, code) in changes {
            // SAFETY: the caller's promise.
            unsafe {
                let old = std::slice::from_raw_parts(at as *const u8, code.len()).to_vec();
                if !mem::put(at, code) {
                    // Every one of them is put back, whatever becomes of the others.
                    let failed = before.iter().rev().filter(|(at, old)| !mem::put(*at, old)).count();
                    return Err(if failed == 0 {
                        ReplaceError::Write(name.to_owned(), at)
                    } else {
                        ReplaceError::NotPutBack { name: name.to_owned(), at }
                    });
                }
                before.push((at, old));
            }
        }
        Ok(())
    }
}

/// Whether `LARP_TITLE_FIXES` leaves the fix `name` in.
fn wanted(switch: Option<&str>, name: &str) -> bool {
    let Some(switch) = switch else { return true };
    crate::crash::default_on(Some(switch))
        && !switch.split(',').any(|part| part.trim().strip_prefix('-').is_some_and(|left_out| left_out.trim() == name))
}

/// A fix's name and what puts it in: whether it went in.
type Fix = (&'static str, unsafe fn(usize, usize) -> bool);

/// In the order PengVIn has them.
const FIXES: [Fix; 15] = [
    ("job_workers", |base, size| unsafe { job_workers::install(base, size) }),
    ("async_job_pool", |base, size| unsafe { async_job_pool::install(base, size) }),
    ("event_pool", |base, size| unsafe { event_pool::install(base, size) }),
    ("task_delete_sync", |base, size| unsafe { task_delete_sync::install(base, size) }),
    ("world_clear_sync", |base, size| unsafe { world_clear_sync::install(base, size) }),
    ("script_shutdown_gc", |base, size| unsafe { script_shutdown_gc::install(base, size) }),
    ("scene_pool", |base, size| unsafe { scene_pool::apply(base, size) }.unwrap_or(false)),
    ("entity_components", |base, size| unsafe { entity_components::install(base, size) }),
    ("entity_lookup", |base, size| unsafe { entity_lookup::install(base, size) } == entity_lookup::Outcome::Placed),
    ("leg_ik_bound", |base, size| unsafe { leg_ik_bound::install(base, size) } == leg_ik_bound::Outcome::Placed),
    ("secmo_colliders", |base, size| unsafe { secmo_colliders::install(base, size) } == secmo_colliders::Outcome::Placed),
    ("ccd_pair_lookup", |base, size| unsafe { ccd_pair_lookup::install(base, size) } == ccd_pair_lookup::Outcome::Placed),
    ("skeleton_bone_lookup", |base, size| unsafe { skeleton_bone_lookup::install(base, size) } == skeleton_bone_lookup::Outcome::Placed),
    ("freed_too_soon", |base, size| unsafe { freed_too_soon::install(base, size) }),
    ("frame_stall", |base, size| unsafe { frame_stall::install(base, size) }),
];

/// Puts in the fixes `LARP_TITLE_FIXES` leaves in, for the one build they are for, and says which did not go in.
/// Call it after the hooks that move or replace code of the title's, which go first.
///
/// # Safety
/// `base..base + size` is the mapped title image, which stays mapped, and no title thread runs yet.
pub unsafe fn install(hash: &str, base: usize, size: usize) {
    if hash != TITLE_HASH {
        return;
    }
    let switch = std::env::var("LARP_TITLE_FIXES").ok();
    let (mut placed, mut left, mut off) = (0, Vec::new(), Vec::new());
    for (name, fix) in FIXES {
        if !wanted(switch.as_deref(), name) {
            off.push(name);
        // SAFETY: the caller's promise.
        } else if unsafe { fix(base, size) } {
            placed += 1;
        } else {
            left.push(name);
        }
    }
    println!("title fixes    {placed} of {} placed{}{}", FIXES.len(), named(", not placed: ", &left), named(", turned off: ", &off));
    tracing::info!(placed, not_placed = left.join(","), off = off.join(","), "title fixes");
    // SAFETY: the caller's promise.
    unsafe { fog::install(base, size) };
    // SAFETY: the same.
    unsafe { ray_room::install(base, size) };
    constants::watch(base);
}

fn named(what: &str, names: &[&str]) -> String {
    if names.is_empty() { String::new() } else { format!("{what}{}", names.join(", ")) }
}

/// How full the title's heap for shader constants is. When it is full the title freezes for seconds and then ends
/// (PengVIn's `constant_heap.rs`, whose account and addresses these are); a line in the log tells that end from others.
mod constants {
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::Duration;

    const BITMAP: usize = 0x760_e170;
    const WORDS: usize = 0x760_e178;
    const UNITS: usize = 0x760_e17c;
    const MADE: usize = 0x760_e1e0;
    /// More words than a heap under 2 GiB has.
    const MOST_WORDS: u32 = 1 << 22;
    const EVERY: Duration = Duration::from_secs(1);

    /// The free units and all of them, once the title has made the heap.
    fn free(base: usize) -> Option<(u32, u32)> {
        // SAFETY: the title's own globals in its image, written once before it sets `MADE`; the bitmap is never given
        // back and changes by locked instructions alone.
        unsafe {
            let made = ((base + MADE) as *const u8).read_volatile();
            let bitmap = ((base + BITMAP) as *const usize).read_volatile();
            let words = ((base + WORDS) as *const u32).read_volatile();
            if made == 0 || bitmap == 0 || words == 0 || words > MOST_WORDS {
                return None;
            }
            let bitmap = std::slice::from_raw_parts(bitmap as *const AtomicU32, words as usize);
            let free = bitmap.iter().map(|word| word.load(Ordering::Relaxed).count_ones()).sum();
            Some((free, ((base + UNITS) as *const u32).read_volatile()))
        }
    }

    /// The tenths of the heap still free, for a line each time there are fewer than ever.
    pub(super) fn tenths(free: u32, units: u32) -> u32 {
        (u64::from(free) * 10 / u64::from(units.max(1))) as u32
    }

    pub(super) fn watch(base: usize) {
        let spawned = std::thread::Builder::new().name("title constants".into()).spawn(move || {
            let mut lowest = 4;
            loop {
                std::thread::sleep(EVERY);
                let Some((free, units)) = free(base) else { continue };
                let now = tenths(free, units);
                if now < lowest {
                    lowest = now;
                    tracing::warn!(free, units, "shader constants: the title's heap is running full");
                }
            }
        });
        if let Err(why) = spawned {
            tracing::warn!(%why, "shader constants: how full the title's heap is will not be logged");
        }
    }
}

#[cfg(test)]
mod tests;
