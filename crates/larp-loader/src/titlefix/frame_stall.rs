//! A stop for a debugger that ends the game after slow frames.
//!
//! When three or more frames in a row were slow and none of the jobs the title lists explains it, its watch over
//! stalled frames stops for a debugger (`int3` at `+0x227_9daa`) and then jumps to its normal return. On a console
//! nothing is attached and nothing happens; here the stop ends the game. Cards of 6 and 8 GB came to it while
//! textures were refused for want of memory. The stop is a `nop` now, and the jump behind it runs as it would.
//!
//! Found by trustno1-coder's Darner (973d06ff, `crates/darner-loader/src/crash.rs`), GPL-3.0-or-later, which steps
//! over it as it is met; the byte written before the start is ours.

use super::{Patched, Site, write};

const STOP: Site = Site {
    at: 0x227_9da5,
    what: "the stop after slow frames",
    bytes: &[
        0xf6, 0xc3, 0x01, // test bl, 1
        0x74, 0x97, // je: the return
        0xcc, // int3
        0xeb, 0x94, // jmp: the return
    ],
};

/// [`STOP`] without its `int3`.
const GOES_ON: [u8; 8] = [0xf6, 0xc3, 0x01, 0x74, 0x97, 0x90, 0xeb, 0x94];

/// # Safety
/// The image of `size` bytes at `base` stays mapped and no thread runs its code yet.
pub(super) unsafe fn install(base: usize, size: usize) -> bool {
    // SAFETY: the caller's promise.
    match unsafe { write(base, size, &STOP, &GOES_ON) } {
        Patched::Done => true,
        left => {
            tracing::warn!(?left, "{} is left as it was", STOP.what);
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Both jumps lead to one place, and only the stop is another byte.
    #[test]
    fn only_the_stop_goes() {
        let to = |at: usize| at as i64 + 2 + i64::from(STOP.bytes[at + 1] as i8);
        assert_eq!(to(3), to(6));
        let changed: Vec<_> = (0..STOP.bytes.len()).filter(|&i| STOP.bytes[i] != GOES_ON[i]).collect();
        assert_eq!(changed, [5]);
        assert_eq!((STOP.at + 5, STOP.bytes[5]), (0x227_9daa, 0xcc));
    }
}
