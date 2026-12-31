// Copyright (C) 2026 the Coroq contributors.
// SPDX-License-Identifier: GPL-3.0-or-later
//! `LARP_RDNA_FLOAT`: float operations of the console written so that an RX 6000 card, which
//! has the same instructions, runs them as such. Other hosts differ from the console in the
//! order of -0 and +0, in NaNs and in the fraction of a tiny negative number, and get several
//! instructions that make up for it; on RDNA 2 those only repeat what the card does.
//!
//! - 1: `max` and `min` alone order -0 below +0 (`v_max_f32`, `v_min_f32`);
//! - 2: the legacy product by what its factors can be ([`Legacy`]);
//! - 4: a clamp between two constants is one `max` and one `min`;
//! - 8: `v_fract_f32` never gives 1.0 by itself.
//!
//! After Coroq's `COROQ_RDNA_FLOAT` (`emit/rdna.rs`); changed for this translator (2026).

use super::super::bitcode::finite::Legacy;
use super::super::bitcode::{Bin, V};
use super::Lower;

pub(super) const MAX_MIN: u32 = 1;
pub(super) const LEGACY: u32 = 2;
pub(super) const MED3: u32 = 4;
pub(super) const FRACT: u32 = 8;
const ALL: u32 = MAX_MIN | LEGACY | MED3 | FRACT;

/// The forms the switch asks for; `None`: not set, or not a number.
fn asked(value: Option<&str>) -> Option<u32> {
    let value = value?.trim();
    if value.eq_ignore_ascii_case("off") {
        return Some(0);
    }
    let bits: Option<u32> = match value.strip_prefix("0x").or_else(|| value.strip_prefix("0X")) {
        Some(hex) => u32::from_str_radix(hex, 16).ok(),
        None => value.parse().ok(),
    };
    bits.map(|bits| bits & ALL)
}

/// The forms used on this host: all on an RX 6000 card, none elsewhere, or what is asked for
/// (never for another maker's card).
fn forms_for(value: Option<&str>, amd: bool, rdna2: bool) -> u32 {
    if !amd {
        return 0;
    }
    asked(value).unwrap_or(if rdna2 { ALL } else { 0 })
}

#[cfg(test)]
thread_local! {
    /// For tests on this thread: the forms used, whatever the host.
    pub(super) static TEST_FORMS: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) };
}

pub(super) fn takes(form: u32) -> bool {
    #[cfg(test)]
    if let Some(forms) = TEST_FORMS.get() {
        return forms & form != 0;
    }
    static ASKED: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    let value = ASKED.get_or_init(|| std::env::var("LARP_RDNA_FLOAT").ok());
    forms_for(value.as_deref(), super::host_is_amd(), super::host_is_rdna2()) & form != 0
}

impl Lower<'_> {
    /// A clamp of one value between two constants. A NaN gives the lower one, as the
    /// hardware's median does (the least of the three).
    pub(super) fn rdna_med3(&mut self, a: V, b: V, c: V) -> Option<V> {
        if !takes(MED3) {
            return None;
        }
        let k = [a, b, c].map(|v| self.s.m.float_k(v));
        let (v, p, q, x, y) = match k {
            [None, Some(x), Some(y)] => (a, b, c, x, y),
            [Some(x), None, Some(y)] => (b, a, c, x, y),
            [Some(x), Some(y), None] => (c, a, b, x, y),
            _ => return None,
        };
        // (Equal bounds may be -0 and +0: left to the general form.)
        if x.is_nan() || y.is_nan() || x == y {
            return None;
        }
        let (low, high) = if x < y { (p, q) } else { (q, p) };
        let raised = self.binary(35, v, low);
        Some(self.binary(36, raised, high))
    }

    /// The legacy product where it needs no comparison, with the same bits; `None`: the general form.
    ///
    /// Measured on an RX 6600 (`formbench.rs`, 2026-12-30), in units of a plain product: `a * b + 0` 1.5 to 2, one
    /// comparison 1.8 to 2.7, the general form (two comparisons) 2.1 to 3.3, one comparison and `+ 0` 2.3 to 3.6, and
    /// DXVK's `min(|a|, |b|) == 0` 2.5 to 4: AMD's compiler does not make one instruction of it, as Coroq has it.
    pub(super) fn rdna_legacy(&mut self, a: V, b: V) -> Option<V> {
        if !takes(LEGACY) {
            return None;
        }
        let c = self.cur;
        let zero = self.s.m.f32(0);
        Some(match self.s.m.legacy_form(a, b) {
            Legacy::Zero => zero,
            Legacy::Square => self.s.m.bin(c, Bin::Mul, a, b),
            Legacy::Plain => self.fmad(a, b, zero),
            Legacy::Compared => return None,
        })
    }
}

#[test]
fn the_switch_reads_a_set_of_forms() {
    assert_eq!(asked(None), None);
    assert_eq!(asked(Some("x")), None);
    assert_eq!(asked(Some(" off ")), Some(0));
    assert_eq!(asked(Some("5")), Some(MAX_MIN | MED3));
    assert_eq!(asked(Some("0x2")), Some(LEGACY));
    assert_eq!(asked(Some("0xff")), Some(ALL));
}

#[test]
fn only_an_rx_6000_card_takes_them_unasked() {
    assert_eq!(forms_for(None, true, true), ALL);
    assert_eq!(forms_for(None, true, false), 0);
    assert_eq!(forms_for(None, false, false), 0);
    assert_eq!(forms_for(Some("0"), true, true), 0);
    assert_eq!(forms_for(Some("15"), true, false), ALL);
    assert_eq!(forms_for(Some("15"), false, false), 0, "another maker's card");
}
