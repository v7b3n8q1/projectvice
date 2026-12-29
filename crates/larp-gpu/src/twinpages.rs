//! Card memory for the depth textures' colour twins ([`crate::resource::Twin`]) only around the title writing through
//! them.
//!
//! The console writes one texture as depth and by shaders both; the host cannot, so each such texture has a second
//! one shaders write, and the barriers copy between the two. Every lamp's shadow maps are such textures: on an 8 GB
//! card some 250 MB lay in twins, each used for a moment in the frames its lamp is drawn anew.
//!
//! Here a twin is a reserved texture (`crate::sparse`, [`Sparse::texture`]) of the same description. Its pages are
//! taken when a list takes the depth texture into unordered access, held while the title may write there, and given
//! back [`KEPT_FOR_MS`] after it left. What a twin held is in the depth texture by then (`HostList::twin_out`), and is
//! copied into it again when the title comes back (`HostList::twin_in`).
//!
//! The one case with nothing to copy from is a texture taken into unordered access from UNDEFINED, or by a layout the
//! copies do not follow, with no word that its contents may go ([`Entry::IntoAsItWas`]): the title may go on with what
//! the twin held. Such a twin is given what the depth texture holds if its pages had gone, and keeps them from then on
//! ([`Open::pinned`]).
//!
//! The method, and much of the code, is Coroq's (GPL-3.0-or-later, `textures/resource/twin_pages.rs`, "the Coroq
//! contributors"); keeping the pages for good is ours.
//!
//! `LARP_TWIN_PAGES`: `1` on every card with tiled resources of tier 2, `0` on none; unset, on RX 6000 cards with a
//! budget under 10 GB.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};

use windows::Win32::Graphics::Direct3D12::{D3D12_RESOURCE_DESC, D3D12_RESOURCE_STATES, ID3D12Resource};

use crate::barriers::LAYOUT_UNDEFINED;
use crate::sparse::{Class, Span, Sparse};

/// The most subresources of a twin on shared pages: a bit each.
const MOST_PARTS: u32 = u64::BITS;
/// How long pages stay after the title left: lamps near the camera are drawn anew every few frames.
const KEPT_FOR_MS: u64 = 10_000;

const FLAG_DISCARD: u32 = 1;

fn on_from(setting: Option<&str>, small_rdna2: bool) -> bool {
    match setting.map(str::trim) {
        Some("0") => false,
        Some("1") => true,
        _ => small_rdna2,
    }
}

fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let setting = std::env::var("LARP_TWIN_PAGES").ok();
        let on = on_from(setting.as_deref(), larp_shader::emit::host_is_rdna2() && crate::cardmem::small_card());
        tracing::info!(on, asked = setting, "depth twins: card memory only while the title writes through them (LARP_TWIN_PAGES)");
        on
    })
}

/// The subresources a barrier names (`[first, mips, slice, slices, plane, planes]`, or one index, or all), a bit each.
fn parts_of(sub: [u32; 6], [mips, slices]: [u32; 2]) -> u64 {
    let every = u64::MAX >> (MOST_PARTS - mips * slices);
    let bit = |mip: u32, slice: u32| 1u64 << (mip + slice * mips);
    match sub {
        [u32::MAX, 0, ..] => every,
        [index, 0, ..] if index < mips * slices => 1 << index,
        [_, 0, ..] => 0,
        [mip, count, slice, across, ..] => (slice..slice.saturating_add(across).min(slices))
            .flat_map(|slice| (mip..mip.saturating_add(count).min(mips)).map(move |mip| (mip, slice)))
            .fold(0, |parts, (mip, slice)| parts | bit(mip, slice)),
    }
}

/// What a barrier of a depth texture says of its twin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Entry {
    /// The title may write from here; the twin is given its contents, or they do not matter.
    Into,
    /// The title may write from here, and nothing gives the twin its contents.
    IntoAsItWas,
    /// The title is done; the depth texture has what the twin held, or it does not matter.
    OutOf,
    /// The title is done, and nothing took what the twin holds.
    OutOfAsItIs,
}

fn unordered(layout: u32) -> bool {
    matches!(layout, crate::barriers::LAYOUT_UNORDERED_ACCESS | 20 | 26)
}

/// The [`Entry`] of a barrier between the title's layouts `[from, to]`; `copied`: one of the two textures is copied
/// into the other at it.
pub(crate) fn entry([from, to]: [u32; 2], flags: u32, copied: bool) -> Option<Entry> {
    let settled = copied || flags & FLAG_DISCARD != 0;
    match (unordered(from), unordered(to)) {
        (false, true) if settled => Some(Entry::Into),
        (false, true) => Some(Entry::IntoAsItWas),
        // (UNDEFINED next: the twin alone has what was written, and the title may come back to it.)
        (true, false) if to == LAYOUT_UNDEFINED => None,
        (true, false) if settled => Some(Entry::OutOf),
        (true, false) => Some(Entry::OutOfAsItIs),
        (false, false) if from == LAYOUT_UNDEFINED => Some(Entry::OutOf),
        _ => None,
    }
}

struct Open<P> {
    /// The subresources the title may write now, by the lists submitted so far.
    parts: u64,
    pages: Option<P>,
    left_at: Option<u64>,
    /// How often pages came with nothing of the twin's in them.
    takes: u64,
    /// The subresources nothing was put into since the last of those.
    unfilled: u64,
    /// The pages are never given back.
    pinned: bool,
}

impl<P> Default for Open<P> {
    fn default() -> Self {
        Self { parts: 0, pages: None, left_at: None, takes: 0, unfilled: 0, pinned: false }
    }
}

impl<P> Open<P> {
    fn taken(&mut self, fresh: bool) {
        if fresh {
            self.takes += 1;
            self.unfilled = u64::MAX;
        }
    }

    /// `parts` are given contents, or gone on with: whether some of them were lost with earlier pages.
    fn fills(&mut self, parts: u64) -> bool {
        let gone = self.takes > 1 && self.unfilled & parts != 0;
        self.unfilled &= !parts;
        gone
    }

    fn enters(&mut self, parts: u64) {
        self.parts |= parts;
        self.left_at = None;
    }

    /// Whether the last of the open subresources was left now.
    fn leaves(&mut self, parts: u64, now: u64) -> bool {
        self.parts &= !parts;
        let left = self.parts == 0 && self.pages.is_some() && self.left_at.is_none();
        if left {
            self.left_at = Some(now);
        }
        left
    }

    fn gives_back(&mut self, left_at: u64) -> Option<P> {
        if self.left_at != Some(left_at) || self.pinned {
            return None;
        }
        self.left_at = None;
        self.pages.take()
    }
}

/// A twin's texture and its pages.
pub(crate) struct Pages {
    memory: Arc<Sparse>,
    shape: [u32; 2],
    open: Mutex<Open<Span>>,
}

/// The twins the title left, by when, oldest first.
static LEFT: Mutex<VecDeque<(u64, Weak<Pages>)>> = Mutex::new(VecDeque::new());

fn lock<T>(of: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Pages {
    /// A twin of description `desc` with no memory of its own. `open`: the title made its depth texture in unordered
    /// access. `None` where twins keep their memory, and for a shape that cannot be mapped whole: the caller makes a
    /// texture as before.
    pub(crate) fn make(
        desc: &D3D12_RESOURCE_DESC,
        state: D3D12_RESOURCE_STATES,
        open: bool,
    ) -> Option<(ID3D12Resource, Arc<Pages>)> {
        let shape = [u32::from(desc.MipLevels), u32::from(desc.DepthOrArraySize)];
        if !on() || !(1..=MOST_PARTS).contains(&(shape[0] * shape[1])) {
            return None;
        }
        let memory = Sparse::texture(desc, state, Class::DepthTwins)?;
        COUNT[MADE].fetch_add(1, Relaxed);
        COUNT[WHOLE_BYTES].fetch_add(memory.size(), Relaxed);
        let pages = Arc::new(Pages { memory, shape, open: Mutex::default() });
        if open {
            pages.moves(crate::barriers::WHOLE, Entry::Into);
            if lock(&pages.open).pages.is_none() {
                return None;
            }
        }
        Some((pages.memory.resource().clone(), pages))
    }

    fn take(&self, open: &mut Open<Span>) -> Option<Arc<Span>> {
        let pages = self.memory.span(0, self.memory.size());
        open.taken(pages.as_ref().is_some_and(Span::fresh));
        pages.map(Arc::new)
    }

    /// Pages for a list whose commands name the twin, held until the list is reset.
    pub(crate) fn for_a_list(&self) -> Option<Arc<Span>> {
        self.take(&mut lock(&self.open))
    }

    /// A barrier recorded: the pages its list holds, so that they are mapped before it runs; and whether the title goes
    /// on with contents that went with earlier pages, for the caller to give it the depth texture's.
    pub(crate) fn recorded(&self, sub: [u32; 6], entry: Entry) -> (Option<Arc<Span>>, bool) {
        let mut open = lock(&self.open);
        match entry {
            Entry::OutOf => return (None, false),
            Entry::OutOfAsItIs => {
                open.pinned = true;
                return (None, false);
            }
            Entry::Into | Entry::IntoAsItWas => {}
        }
        let pages = self.take(&mut open);
        let gone = open.fills(parts_of(sub, self.shape));
        if entry == Entry::IntoAsItWas {
            if !open.pinned {
                open.pinned = true;
                COUNT[PINNED].fetch_add(1, Relaxed);
            }
            COUNT[LOST].fetch_add(u64::from(gone), Relaxed);
        }
        (pages, gone && entry == Entry::IntoAsItWas)
    }

    /// The barrier's list is submitted, in the title's order.
    pub(crate) fn moves(self: &Arc<Self>, sub: [u32; 6], entry: Entry) {
        let parts = parts_of(sub, self.shape);
        let mut open = lock(&self.open);
        if matches!(entry, Entry::OutOf | Entry::OutOfAsItIs) {
            let now = crate::host::now_ms();
            let left = open.leaves(parts, now);
            drop(open);
            if left {
                lock(&LEFT).push_back((now, Arc::downgrade(self)));
            }
            return;
        }
        if open.pages.is_none() {
            let pages = self.memory.span(0, self.memory.size());
            open.taken(pages.as_ref().is_some_and(Span::fresh));
            open.pages = pages;
        }
        open.enters(parts);
    }
}

impl Drop for Pages {
    fn drop(&mut self) {
        COUNT[MADE].fetch_sub(1, Relaxed);
        COUNT[WHOLE_BYTES].fetch_sub(self.memory.size(), Relaxed);
        if self.open.get_mut().unwrap_or_else(PoisonError::into_inner).pinned {
            let _ = COUNT[PINNED].fetch_update(Relaxed, Relaxed, |n| Some(n.saturating_sub(1)));
        }
    }
}

/// Once a frame: the pages of the twins left long enough ago go back.
pub(crate) fn tick() {
    give_back(crate::host::now_ms().saturating_sub(KEPT_FOR_MS));
}

/// For tests: every twin the title left, however lately.
#[cfg(test)]
pub(crate) fn give_back_all() {
    give_back(u64::MAX);
}

fn give_back(due: u64) {
    loop {
        let next = {
            let mut left = lock(&LEFT);
            if left.front().is_none_or(|&(at, _)| at > due) {
                return;
            }
            left.pop_front()
        };
        if let Some((at, pages)) = next
            && let Some(pages) = pages.upgrade()
        {
            let back = lock(&pages.open).gives_back(at);
            drop(back);
        }
    }
}

const MADE: usize = 0;
const WHOLE_BYTES: usize = 1;
const PINNED: usize = 2;
const LOST: usize = 3;

static COUNT: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

/// For the memory line: twins on shared pages; MB they would take each with its own memory; MB they hold; those that
/// keep their pages; and how often the title went on with contents whose pages had gone.
pub(crate) fn figures() -> [u64; 5] {
    let [made, whole, pinned, lost] = COUNT.each_ref().map(|n| n.load(Relaxed));
    [made, whole >> 20, crate::sparse::held(Class::DepthTwins) >> 20, pinned, lost]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::barriers::WHOLE;

    const DEPTH_WRITE: u32 = 4;
    const SHADER_RESOURCE: u32 = 6;

    #[test]
    fn small_rx_6000_cards_share_the_pages_unless_the_switch_says_otherwise() {
        for (setting, small, on) in [
            (None, true, true),
            (None, false, false),
            (Some("1"), false, true),
            (Some(" 0 "), true, false),
            (Some("words"), true, true),
        ] {
            assert_eq!(on_from(setting, small), on, "{setting:?} {small}");
        }
    }

    #[test]
    fn a_barrier_opens_or_closes_the_parts_it_names() {
        let cube = [1, 6];
        assert_eq!(parts_of(WHOLE, cube), 0b11_1111);
        assert_eq!(parts_of([4, 0, 0, 0, 0, 0], cube), 0b1_0000);
        assert_eq!(parts_of([6, 0, 0, 0, 0, 0], cube), 0, "past the end");
        assert_eq!(parts_of([0, 1, 2, 3, 0, 1], cube), 0b1_1100);
        assert_eq!(parts_of([0, u32::MAX, 4, u32::MAX, 0, 1], cube), 0b11_0000);
        assert_eq!(parts_of([1, 1, 0, 2, 0, 1], [2, 2]), 0b1010);
        assert_eq!(parts_of(WHOLE, [1, 64]), u64::MAX);
    }

    #[test]
    fn what_a_barrier_says_of_the_twin() {
        for uav in [3, 20, 26] {
            for other in [0, DEPTH_WRITE, SHADER_RESOURCE] {
                assert_eq!(entry([other, uav], 0, true), Some(Entry::Into));
                assert_eq!(entry([other, uav], 0, false), Some(Entry::IntoAsItWas), "no copy follows it");
                assert_eq!(entry([uav, other], 0, true), Some(Entry::OutOf));
                assert_eq!(entry([uav, other], 0, false), Some(Entry::OutOfAsItIs));
            }
            assert_eq!(entry([LAYOUT_UNDEFINED, uav], 0, false), Some(Entry::IntoAsItWas));
            assert_eq!(entry([LAYOUT_UNDEFINED, uav], FLAG_DISCARD, false), Some(Entry::Into));
            assert_eq!(entry([uav, LAYOUT_UNDEFINED], 0, false), None, "the twin alone has what was written");
            assert_eq!(entry([uav, 3], 0, false), None);
        }
        assert_eq!(entry([LAYOUT_UNDEFINED, DEPTH_WRITE], 0, false), Some(Entry::OutOf));
        assert_eq!(entry([DEPTH_WRITE, SHADER_RESOURCE], 0, false), None);
    }

    #[test]
    fn pages_go_back_once_the_last_part_was_left_long_enough() {
        let mut open = Open { pages: Some("pages"), ..Open::default() };
        open.enters(0b111);
        assert!(!open.leaves(0b011, 5), "a part is open still");
        assert!(open.leaves(0b100, 6));
        assert!(!open.leaves(0b100, 7), "left once");
        open.enters(0b001);
        assert_eq!(open.gives_back(6), None, "in use again");
        assert!(open.leaves(0b001, 9));
        assert_eq!(open.gives_back(6), None, "left later than that");
        open.pinned = true;
        assert_eq!(open.gives_back(9), None, "kept for good");
        open.pinned = false;
        assert_eq!(open.gives_back(9), Some("pages"));
        assert!(!open.leaves(0b111, 12), "nothing to give back");
    }

    #[test]
    fn contents_are_lost_only_with_pages_that_had_gone() {
        let mut open = Open::<()>::default();
        open.taken(true);
        assert!(!open.fills(0b111), "nothing held before the first pages");
        open.taken(false);
        assert!(!open.fills(0b001), "the pages it was left in");
        open.taken(true);
        assert!(open.fills(0b010) && !open.fills(0b010) && open.fills(0b110));
    }
}
