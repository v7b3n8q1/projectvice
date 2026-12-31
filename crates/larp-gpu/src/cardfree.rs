//! How much of the card's memory is really free, whoever holds it.
//!
//! What a process is told ([`crate::host::Host::video_memory`]) is its budget, the system's word on how much it had
//! better use. On an RX 6600 it stood at 6.7 GB while all programs together held 7.0 of the card's 8: more than a
//! gigabyte lay idle, and 335 MB of the game's memory lay off the card and slowed every frame. The system lets a
//! process go over its budget while there is room.
//!
//! The figure is the system's own counter, `GPU Adapter Memory`, by the card's LUID: read on the probe's thread, when
//! memory is brought back ([`crate::vramprobe`]).

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use windows_sys::Win32::System::Performance::*;

/// Left free on the card whatever is brought back: the desktop and other programs need some at any moment.
const LEFT: u64 = 384 << 20;
/// The most a process goes over its budget.
const OVER: u64 = 768 << 20;

/// Left free by what the layer takes on its own account ([`lifted`]): more than [`LEFT`], so a repair still has room.
const LEFT_TO_ALL: u64 = 512 << 20;
/// How often the card is asked.
const EVERY: std::time::Duration = std::time::Duration::from_secs(2);

/// `LARP_REAL_ROOM=0`: the card counts as full by the system's budget alone, and a repair holds room back whether or not
/// the card has it. In the play of 2026-12-30 the textures were thinned to the most for minutes so, with 1.4 GB of an
/// RX 6600 free.
pub(crate) fn real_room() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| crate::enabled_by_default("LARP_REAL_ROOM"))
}

/// Free on the card at the last look, and one; 0: not known.
static FREE: AtomicU64 = AtomicU64::new(0);
/// What this process may hold for [`LEFT_TO_ALL`] to stay free, by the last look; 0: not known. (Kept as the whole and not
/// as the room: it stays true while the use grows between two looks.)
static MOST: AtomicU64 = AtomicU64::new(0);
/// Repairs that found memory moved off the card while the use was over the system's budget.
static MOVED_OFF: AtomicU32 = AtomicU32::new(0);

/// Asks the card every [`EVERY`] from now on, on a thread of its own: the counter is slow to read.
pub(crate) fn start() {
    static START: std::sync::Once = std::sync::Once::new();
    START.call_once(|| {
        if !on() || !real_room() {
            return;
        }
        let _ = std::thread::Builder::new().name("larp-card-free".into()).spawn(|| {
            loop {
                let seen = crate::host::host().and_then(|host| Some((host.video_memory()?[1], free(host.adapter_and_luid()?, host.video_memory()?[1])?)));
                FREE.store(seen.map_or(0, |(_, free)| free + 1), Relaxed);
                MOST.store(seen.map_or(0, |(used, free)| (used + free).saturating_sub(LEFT_TO_ALL)), Relaxed);
                std::thread::sleep(EVERY);
            }
        });
    });
}

/// Free on the card beyond what is always left, in bytes, by the last look; `None`: not known.
pub(crate) fn to_spare() -> Option<u64> {
    FREE.load(Relaxed).checked_sub(1).map(|free| free.saturating_sub(LEFT))
}

/// The system's `budget`, or more where the card has it free.
pub(crate) fn lifted(budget: u64) -> u64 {
    // Twice memory was moved off the card over the budget: the system means it.
    if MOVED_OFF.load(Relaxed) >= 2 { budget } else { lifted_to(budget, MOST.load(Relaxed)) }
}

fn lifted_to(budget: u64, most: u64) -> u64 {
    budget.max(most.min(budget + OVER))
}

/// A repair found `off` bytes off the card with `used` in use under the system's `budget`.
pub(crate) fn found_off(off: u64, used: u64, budget: u64) {
    if real_room() && off >= 64 << 20 && used > budget && MOVED_OFF.fetch_add(1, Relaxed) == 1 {
        tracing::info!("card memory: the system moves memory off the card over its budget; the budget is kept to from now on");
    }
}

/// `LARP_VRAM_OVER_BUDGET=0`: the budget is kept to, as before.
fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("LARP_VRAM_OVER_BUDGET").map_or(true, |v| v.trim() != "0"))
}

/// The counter's name for the adapter with `high` and `low` of its LUID, up to its number among linked ones.
fn instance(high: i32, low: u32) -> String {
    format!("luid_0x{high:08x}_0x{low:08x}_")
}

/// Bytes of the adapter's own memory all programs hold together.
fn held(high: i32, low: u32) -> Option<u64> {
    let path: Vec<u16> = "\\GPU Adapter Memory(*)\\Dedicated Usage\0".encode_utf16().collect();
    let wanted = instance(high, low);
    let mut query = std::ptr::null_mut();
    // SAFETY: plain calls with our own places for the answers; the query is closed below.
    unsafe {
        if PdhOpenQueryW(std::ptr::null(), 0, &mut query) != 0 {
            return None;
        }
        let read = || {
            let mut counter = std::ptr::null_mut();
            if PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut counter) != 0 || PdhCollectQueryData(query) != 0 {
                return None;
            }
            let (mut size, mut count) = (0u32, 0u32);
            if PdhGetFormattedCounterArrayW(counter, PDH_FMT_LARGE, &mut size, &mut count, std::ptr::null_mut()) != PDH_MORE_DATA {
                return None;
            }
            // (Names lie behind the items, in the same place: on 8 bytes, as the items ask.)
            let mut place = vec![0u64; (size as usize).div_ceil(8)];
            let items = place.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            if PdhGetFormattedCounterArrayW(counter, PDH_FMT_LARGE, &mut size, &mut count, items) != 0 {
                return None;
            }
            let mut sum = None;
            for item in std::slice::from_raw_parts(items, count as usize) {
                let name = windows::core::PCWSTR(item.szName).to_string().unwrap_or_default().to_ascii_lowercase();
                if name.starts_with(&wanted) {
                    *sum.get_or_insert(0) += u64::try_from(item.FmtValue.Anonymous.largeValue).unwrap_or(0);
                }
            }
            sum
        };
        let sum = read();
        PdhCloseQuery(query);
        sum
    }
}

/// Free on the adapter of `all` bytes and this LUID, with `used` of it this process's.
fn free((all, high, low): (u64, i32, u32), used: u64) -> Option<u64> {
    // Under a figure that cannot be (a card's memory counted wrong) the budget holds.
    held(high, low).filter(|&held| held >= used / 2 && held <= all).map(|held| all - held)
}

/// Room to bring memory back into: under the budget, `spare` left; or more where the card has it.
fn room_of(budget: u64, used: u64, spare: u64, free: Option<u64>) -> u64 {
    let under = budget.saturating_sub(used).saturating_sub(spare);
    let over = free.map_or(0, |free| free.saturating_sub(LEFT).min((budget + OVER).saturating_sub(used)));
    under.max(over)
}

/// [`room_of`] of this card now, and what is free on it, if known.
pub(crate) fn room(budget: u64, used: u64, spare: u64) -> (u64, Option<u64>) {
    let free = crate::host::host().filter(|_| on()).and_then(|host| free(host.adapter_and_luid()?, used));
    (room_of(budget, used, spare, free), free)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MB: u64 = 1 << 20;

    #[test]
    fn the_cards_free_memory_counts_beyond_the_budget_but_not_all_of_it() {
        // The play of 2026-12-29: 141 MB under the budget, 1,210 free on the card, 335 off it.
        assert_eq!(room_of(6737 * MB, 6596 * MB, 96 * MB, None), 45 * MB);
        assert_eq!(room_of(6737 * MB, 6596 * MB, 96 * MB, Some(1210 * MB)), 826 * MB);
        // Never more than so much over the budget.
        assert_eq!(room_of(6000 * MB, 6700 * MB, 96 * MB, Some(1400 * MB)), 68 * MB);
        // A card that is full is full.
        assert_eq!(room_of(6737 * MB, 6596 * MB, 96 * MB, Some(200 * MB)), 45 * MB);
        assert_eq!(room_of(6737 * MB, 7600 * MB, 96 * MB, Some(100 * MB)), 0);
    }

    #[test]
    fn the_budget_is_lifted_only_to_what_the_card_has() {
        // The play of 2026-12-30, 22:21:42: 6,853 MB used under 6,906, 781 free.
        assert_eq!(lifted_to(6906 * MB, (6853 + 781) * MB - LEFT_TO_ALL), 7122 * MB);
        // A card that is full, or not asked: the system's word.
        assert_eq!(lifted_to(6906 * MB, 6500 * MB), 6906 * MB);
        assert_eq!(lifted_to(6906 * MB, 0), 6906 * MB);
        // An empty card of 16 GB: no more than so much over.
        assert_eq!(lifted_to(6906 * MB, 14_000 * MB), 6906 * MB + OVER);
    }

    #[test]
    fn the_counter_names_an_adapter_by_its_luid() {
        assert_eq!(instance(0, 0x1_2ABC), "luid_0x00000000_0x00012abc_");
    }

    #[test]
    #[ignore = "asks the system and a D3D12 device"]
    fn the_card_says_what_is_held() {
        let host = crate::host::host().expect("a D3D12 device");
        let (all, high, low) = host.adapter_and_luid().unwrap();
        let start = std::time::Instant::now();
        let held = held(high, low).expect("the system's counter");
        let first = start.elapsed();
        let start = std::time::Instant::now();
        assert!(super::held(high, low).is_some());
        println!("read in {first:?}, again in {:?}", start.elapsed());
        println!("{} of {} MB held", held >> 20, all >> 20);
        assert!(held > 0 && held <= all);
    }
}
