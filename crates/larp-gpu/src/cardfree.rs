//! How much of the card's memory is really free, whoever holds it.
//!
//! What a process is told ([`crate::host::Host::video_memory`]) is its budget, the system's word on how much it had
//! better use. On an RX 6600 it stood at 6.7 GB while all programs together held 7.0 of the card's 8: more than a
//! gigabyte lay idle, and 335 MB of the game's memory lay off the card and slowed every frame. The system lets a
//! process go over its budget while there is room.
//!
//! The figure is the system's own counter, `GPU Adapter Memory`, by the card's LUID: read on the probe's thread, when
//! memory is brought back ([`crate::vramprobe`]).

use windows_sys::Win32::System::Performance::*;

/// Left free on the card whatever is brought back: the desktop and other programs need some at any moment.
const LEFT: u64 = 384 << 20;
/// The most a process goes over its budget.
const OVER: u64 = 768 << 20;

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

/// Room to bring memory back into: under the budget, `spare` left; or more where the card has it.
fn room_of(budget: u64, used: u64, spare: u64, free: Option<u64>) -> u64 {
    let under = budget.saturating_sub(used).saturating_sub(spare);
    let over = free.map_or(0, |free| free.saturating_sub(LEFT).min((budget + OVER).saturating_sub(used)));
    under.max(over)
}

/// [`room_of`] of this card now, and what is free on it, if known.
pub(crate) fn room(budget: u64, used: u64, spare: u64) -> (u64, Option<u64>) {
    let free = crate::host::host().filter(|_| on()).and_then(|host| {
        let (all, high, low) = host.adapter_and_luid()?;
        // Under a figure that cannot be (a card's memory counted wrong) the budget holds.
        held(high, low).filter(|&held| held >= used / 2 && held <= all).map(|held| all - held)
    });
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
    fn the_counter_names_an_adapter_by_its_luid() {
        assert_eq!(instance(0, 0x1_2ABC), "luid_0x00000000_0x00012abc_");
    }

    #[test]
    #[ignore = "asks the system and a D3D12 device"]
    fn the_card_says_what_is_held() {
        let host = crate::host::host().expect("a D3D12 device");
        let (all, high, low) = host.adapter_and_luid().unwrap();
        let held = held(high, low).expect("the system's counter");
        println!("{} of {} MB held", held >> 20, all >> 20);
        assert!(held > 0 && held <= all);
    }
}
