//! Fog, haze and clouds marched in fewer pixels (`LARP_LIGHT_FOG=1`).
//!
//! The volume system's set-up (`+0x1ee_d9bf`) takes 3/8 of the render size for its ray march images, or 1/2 with the
//! title's own full resolution setting, and every step after it takes its size from them. The march and its lamp
//! lights are among the dear steps of a wet night with many lamps, and their price follows their pixels. With this on
//! the 3/8 is a 1/4: 44% of the pixels. The 1/2 stays.
//!
//! From a proposal to PengVIn (patch 4a9a805 by theatrical-capybara-0971, `fog_size.rs`), GPL-3.0-or-later: +2 to +5 fps
//! in rain on an RX 7900 XT at 1440p, nothing when dry.

use super::{Patched, Site, write};

/// (width, height) * 3 / 8, between the read of the render size and the rounding both shares have in common.
const SHARE: Site = Site {
    at: 0x1ee_d9c9,
    what: "the fog's share of the render size",
    bytes: &[
        0xc5, 0xf9, 0xfe, 0xc8, // vpaddd xmm1, xmm0, xmm0
        0xc5, 0xf9, 0xfe, 0xc1, // vpaddd xmm0, xmm0, xmm1
        0xc5, 0xf1, 0x72, 0xe0, 0x1f, // vpsrad xmm1, xmm0, 31
        0xc5, 0xf1, 0x72, 0xd1, 0x1d, // vpsrld xmm1, xmm1, 29
        0xc5, 0xf9, 0xfe, 0xc1, // vpaddd xmm0, xmm0, xmm1
        0xc5, 0xf9, 0x72, 0xe0, 0x03, // vpsrad xmm0, xmm0, 3
    ],
};
/// `vpsrld xmm0, xmm0, 2`. Sizes are positive, so the rounding of negatives can go.
const QUARTER: [u8; 5] = [0xc5, 0xf9, 0x72, 0xd0, 0x02];

/// The quarter, with `nop` up to the length of [`SHARE`].
fn quarter() -> Vec<u8> {
    let mut code = QUARTER.to_vec();
    code.resize(SHARE.bytes.len(), 0x90);
    code
}

/// # Safety
/// The image of `size` bytes at `base` stays mapped and no thread runs its code yet.
pub(super) unsafe fn at(base: usize, size: usize) -> Patched {
    // SAFETY: the caller's promise.
    unsafe { write(base, size, &SHARE, &quarter()) }
}

/// # Safety
/// As [`at`].
pub(super) unsafe fn install(base: usize, size: usize) {
    if std::env::var("LARP_LIGHT_FOG").ok().as_deref().map(str::trim) != Some("1") {
        return;
    }
    // SAFETY: the caller's promise.
    match unsafe { at(base, size) } {
        Patched::Done => println!("light fog      fog and clouds at a quarter of the render size"),
        left => println!("light fog      left as it was: {} ({left:?})", SHARE.what),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs the code on a size, as the title does: in and out through memory at rcx and rdx.
    fn run(code: &[u8], size: [i32; 4]) -> [i32; 4] {
        let mut whole = vec![0xc5, 0xfa, 0x6f, 0x01]; // vmovdqu xmm0, [rcx]
        whole.extend(code);
        whole.extend([0xc5, 0xfa, 0x7f, 0x02, 0xc3]); // vmovdqu [rdx], xmm0; ret
        let page = crate::titlefix::mem::code(&whole).unwrap();
        let mut out = [0i32; 4];
        // SAFETY: position-independent code of the test's own, which reads and writes 16 bytes.
        unsafe {
            let f: unsafe extern "win64" fn(*const i32, *mut i32) = std::mem::transmute(page.as_ptr());
            f(size.as_ptr(), out.as_mut_ptr());
        }
        out
    }

    #[test]
    fn three_eighths_become_a_quarter() {
        assert_eq!(quarter().len(), SHARE.bytes.len());
        if !std::is_x86_feature_detected!("avx") {
            return;
        }
        let size = [1129, 635, 0, 0];
        assert_eq!(run(SHARE.bytes, size), [423, 238, 0, 0]);
        assert_eq!(run(&quarter(), size), [282, 158, 0, 0]);
    }
}
