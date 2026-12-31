//! More room for the structures rays are traced through (`LARP_RT_ROOM`, on; `0`: the title's own).
//!
//! At Low ray tracing, and at Medium with a Series S's settings, the title lets all these structures together take
//! 250 MiB. One that finds no room is left out of the frame, and the title takes the rest for full. In a crowd that
//! never settles: the same structures are given back and built anew in every frame. This gives both the 500 MiB the
//! title has for the larger console at Medium.
//!
//! It is the size of a pool of the title's own memory (`+0x5b1_a6e0`), which is made once. What the card holds are this
//! layer's structures, one for each the title has at the time: it can become more where the title left some out.
//!
//! The change is Avngr001's, from Darner (5c4ab2d7), by way of Tequila (pull request 450 by BadmanMassive),
//! GPL-3.0-or-later. Measured there on an RTX 3070 with 8 GB in a crowded airport: from 25.7 to 29.9 frames a second,
//! the whole card's memory the same. Not measured on a Radeon. The line about its use is ours.

use std::time::Duration;

use super::{Patched, Site, matches, write};

/// Where the title writes the size at Low: `mov qword ptr [+0x842_07e0], 0xfa0_0000`.
const LOW: Site = Site {
    at: 0x325_e763,
    what: "the room for ray tracing structures at Low",
    bytes: &[0x48, 0xc7, 0x05, 0x72, 0x20, 0x1c, 0x05, 0x00, 0x00, 0xa0, 0x0f],
};
/// And at Medium with a Series S's settings: `mov eax, 0xfa0_0000`.
const MEDIUM: Site =
    Site { at: 0x325_e7e1, what: "the room for ray tracing structures at Medium", bytes: &[0xb8, 0x00, 0x00, 0xa0, 0x0f] };

/// 500 MiB, the last four bytes of both.
const ROOM: u32 = 500 << 20;

/// The size of the pool as it was made, and the bytes of it in use.
const SIZE: usize = 0x842_07f0;
const USED: usize = 0x840_db10;
const EVERY: Duration = Duration::from_secs(1);
/// Its use is worth a line from the title's own size less a fifth, and again for each so much more.
const FROM: u64 = 200;
const STEP: u64 = 50;

fn with_room(site: &Site) -> Vec<u8> {
    let mut code = site.bytes.to_vec();
    let number = code.len() - 4;
    code[number..].copy_from_slice(&ROOM.to_le_bytes());
    code
}

/// Both or none.
///
/// # Safety
/// The image of `size` bytes at `base` stays mapped and no thread runs its code yet.
pub(super) unsafe fn at(base: usize, size: usize) -> Patched {
    for site in [&LOW, &MEDIUM] {
        // SAFETY: the caller's promise.
        let there = unsafe { matches(base, size, site) };
        if there != Patched::Done {
            return there;
        }
    }
    for site in [&LOW, &MEDIUM] {
        // SAFETY: the caller's promise.
        let done = unsafe { write(base, size, site, &with_room(site)) };
        if done != Patched::Done {
            return done;
        }
    }
    Patched::Done
}

/// # Safety
/// As [`at`].
pub(super) unsafe fn install(base: usize, size: usize) {
    if !crate::crash::default_on(std::env::var("LARP_RT_ROOM").ok().as_deref()) {
        println!("ray room       left as it was (LARP_RT_ROOM)");
        tracing::info!("ray room: the title's own size (LARP_RT_ROOM)");
    } else {
        // SAFETY: the caller's promise.
        match unsafe { at(base, size) } {
            Patched::Done => {
                println!("ray room       ray tracing structures may take {} MB at Low and Medium", ROOM >> 20);
                tracing::info!(mb = ROOM >> 20, "ray room: at Low, and at Medium with a Series S's settings");
            }
            left => {
                println!("ray room       left as it was: {} ({left:?})", LOW.what);
                tracing::warn!(?left, "ray room: not the code expected, the title keeps its own size");
                return;
            }
        }
    }
    watch(base);
}

/// The step `used` MB reach, 0 below [`FROM`].
fn step(used: u64) -> u64 {
    if used < FROM { 0 } else { (used - FROM) / STEP + 1 }
}

/// A line each time more of the room is in use than ever: over 250 MB, the title would have left structures out.
fn watch(base: usize) {
    let spawned = std::thread::Builder::new().name("ray room".into()).spawn(move || {
        let mut most = 0;
        loop {
            std::thread::sleep(EVERY);
            // SAFETY: two aligned numbers of the title's own in its image, which stays mapped; only read.
            let [used, size] = [USED, SIZE].map(|at| unsafe { ((base + at) as *const u64).read_volatile() } >> 20);
            if size != 0 && step(used) > most {
                most = step(used);
                tracing::info!(used_mb = used, of_mb = size, "ray room: more in use than before");
            }
        }
    });
    if let Err(why) = spawned {
        tracing::warn!(%why, "ray room: its use will not be logged");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::titlefix::mem::{Access, Mapping};

    #[test]
    fn only_the_number_is_another() {
        for site in [&LOW, &MEDIUM] {
            let (now, number) = (with_room(site), site.bytes.len() - 4);
            assert_eq!(now[..number], site.bytes[..number]);
            assert_eq!(u32::from_le_bytes(site.bytes[number..].try_into().unwrap()) >> 20, 250);
            assert_eq!(u32::from_le_bytes(now[number..].try_into().unwrap()) >> 20, 500);
        }
    }

    #[test]
    fn both_or_none() {
        let size = 0x326_0000;
        let mut image = Mapping::anonymous(size, Access::ReadWrite).unwrap();
        image[LOW.at..LOW.at + LOW.bytes.len()].copy_from_slice(LOW.bytes);
        let base = image.addr();
        // SAFETY: the test's own pages, which nothing runs.
        unsafe {
            assert_eq!(at(base, size), Patched::Differs);
            assert_eq!(image[LOW.at..LOW.at + LOW.bytes.len()], *LOW.bytes);
            image[MEDIUM.at..MEDIUM.at + MEDIUM.bytes.len()].copy_from_slice(MEDIUM.bytes);
            assert_eq!(at(base, size), Patched::Done);
        }
        assert_eq!(image[LOW.at..LOW.at + LOW.bytes.len()], *with_room(&LOW));
        assert_eq!(image[MEDIUM.at..MEDIUM.at + MEDIUM.bytes.len()], *with_room(&MEDIUM));
    }

    #[test]
    fn a_line_for_each_fifty_more() {
        assert_eq!([0, 199, 200, 249, 250, 499, 500].map(step), [0, 0, 1, 1, 2, 6, 7]);
    }
}
