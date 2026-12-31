// Copyright (C) 2026 the Coroq contributors.
// SPDX-License-Identifier: GPL-3.0-or-later
//! Floats proved finite from how they are made, and the cheapest exact form of the console's
//! legacy product (`0 * anything = +0`) that follows. The proof is Coroq's (`finite_below`,
//! `bitcode/amd.rs`), with clamps between two constants added; the forms keep the sign of
//! zero too, which Coroq's do not (2026). One difference is left: a negative product too small
//! for a float gives +0 where the console gives -0.

use super::{Bin, Cast, Module, Op, TypeDef, V};

/// How far back a proof looks.
const DEPTH: u32 = 12;

/// The product `0 * anything = +0` of two values, by what is known of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Legacy {
    /// A factor is a zero: +0.
    Zero,
    /// A value by itself: the plain product.
    Square,
    /// No zero can meet an infinity or a NaN: `a * b + 0` (the sum makes a -0 a +0).
    Plain,
    /// A zero may meet an infinity or a NaN: the factors have to be compared.
    Compared,
}

impl Module {
    /// An `e` with `|v| <= 2^e` when `v` is a float that is never an infinity or a NaN,
    /// whatever the program is given; `None` when that is not seen within `depth` steps.
    pub(crate) fn finite_below(&self, v: V, depth: u32) -> Option<i32> {
        if let Some(k) = self.float_k(v) {
            return k.is_finite().then(|| ((k.to_bits() >> 23) & 0xFF) as i32 - 126);
        }
        let V::Inst(i) = v else { return None };
        let depth = depth.checked_sub(1)?;
        let inst = &self.insts[i as usize];
        if self.types[inst.ty.0 as usize] != TypeDef::Float {
            return None;
        }
        let of = |x: V| self.finite_below(x, depth);
        let held = |e: i32| (e <= 126).then_some(e);
        match &inst.op {
            Op::Cast(Cast::UiToFp | Cast::SiToFp, x) => match self.types[self.type_of(*x).0 as usize] {
                TypeDef::Int(bits) if bits <= 64 => Some(bits as i32),
                _ => None,
            },
            // A register is held as an integer: a float's bits, read as a float again.
            Op::Cast(Cast::Bitcast, V::Inst(j)) => match self.insts[*j as usize].op {
                Op::Cast(Cast::Bitcast, x) if self.types[self.type_of(x).0 as usize] == TypeDef::Float => of(x),
                _ => None,
            },
            Op::Bin(Bin::Mul, a, b) => held(of(*a)? + of(*b)?),
            Op::Bin(Bin::Add | Bin::Sub, a, b) => held(of(*a)?.max(of(*b)?) + 1),
            Op::Select(_, a, b) => Some(of(*a)?.max(of(*b)?)),
            Op::Call(f, args) => {
                let code = args.first().and_then(|&code| self.int_value(code))?;
                match (self.funcs[*f as usize].name.as_str(), code, &args[1..]) {
                    ("dx.op.unary.f32", 6, [x]) => of(*x),
                    // Saturate: a NaN gives 0.
                    ("dx.op.unary.f32", 7, [_]) => Some(0),
                    // Cosine, sine and fraction of a finite value.
                    ("dx.op.unary.f32", 12 | 13 | 22, [x]) => of(*x).map(|_| 0),
                    ("dx.op.unary.f32", 26..=29, [x]) => of(*x).map(|e| e.max(0)),
                    ("dx.op.binary.f32", 35 | 36, [a, b]) => {
                        self.clamped_below(code, *a, *b).or_else(|| Some(of(*a)?.max(of(*b)?)))
                    }
                    ("dx.op.tertiary.f32", 46, [a, b, c]) => {
                        let product = held(of(*a)? + of(*b)?)?;
                        held(product.max(of(*c)?) + 1)
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// `max(min(x, k), l)` or `min(max(x, k), l)` of two finite constants: within them for
    /// every `x` (the inner one gives `k` for a NaN).
    fn clamped_below(&self, code: i64, a: V, b: V) -> Option<i32> {
        let split = |a: V, b: V| {
            let (ka, kb) = (self.float_k(a), self.float_k(b));
            match (ka, kb) {
                (None, Some(k)) => Some((a, k)),
                (Some(k), None) => Some((b, k)),
                _ => None,
            }
        };
        let (mut inner, outer) = split(a, b)?;
        // (the inner result may have gone through an integer register)
        while let V::Inst(i) = inner
            && let Op::Cast(Cast::Bitcast, x) = self.insts[i as usize].op
        {
            inner = x;
        }
        let V::Inst(i) = inner else { return None };
        let Op::Call(f, args) = &self.insts[i as usize].op else { return None };
        let [turn, x, y] = args[..] else { return None };
        let opposite = if code == 35 { 36 } else { 35 };
        if self.funcs[*f as usize].name != "dx.op.binary.f32" || self.int_value(turn) != Some(opposite) {
            return None;
        }
        let (_, inside) = split(x, y)?;
        let exponent = |k: f32| k.is_finite().then(|| ((k.to_bits() >> 23) & 0xFF) as i32 - 126);
        Some(exponent(outer)?.max(exponent(inside)?))
    }

    /// The cheapest form of the legacy product of `a` and `b` that gives the same bits.
    pub(crate) fn legacy_form(&self, a: V, b: V) -> Legacy {
        let known = [a, b].map(|v| self.float_k(v));
        if known.iter().flatten().any(|&k| k == 0.0) {
            return Legacy::Zero;
        }
        if a == b {
            return Legacy::Square;
        }
        if known.iter().flatten().any(|k| k.is_normal()) {
            return Legacy::Plain;
        }
        match [a, b].map(|v| self.finite_below(v, DEPTH).is_some()) {
            [true, true] => Legacy::Plain,
            _ => Legacy::Compared,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::emit::bitcode::Attr;

    struct Kit {
        m: Module,
        b: usize,
        unary: V,
        binary: V,
        /// Two values nothing is known of.
        any: [V; 2],
    }

    fn kit() -> Kit {
        let mut m = Module::default();
        let (i32t, f32t) = (m.int(32), m.float());
        let one = m.func_ty(f32t, vec![i32t, f32t]);
        let two = m.func_ty(f32t, vec![i32t, f32t, f32t]);
        let load = m.func_ty(f32t, vec![i32t]);
        for ty in [one, two, load] {
            m.ptr(ty);
        }
        let unary = m.function("dx.op.unary.f32", one, Some(Attr::ReadNone), false);
        let binary = m.function("dx.op.binary.f32", two, Some(Attr::ReadNone), false);
        let loads = m.function("dx.op.bufferLoad.f32", load, Some(Attr::ReadOnly), false);
        let b = m.new_block();
        let any = [0, 1].map(|k| {
            let k = m.i32(k);
            m.call(b, loads, vec![k])
        });
        Kit { m, b, unary, binary, any }
    }

    #[test]
    fn a_value_from_memory_is_not_taken_for_finite() {
        let Kit { mut m, b, unary, any: [x, y], .. } = kit();
        let (two, sine, root) = (m.f32(2.0f32.to_bits()), m.i32(13), m.i32(24));
        let product = m.bin(b, Bin::Mul, x, two);
        let sine = m.call(b, unary, vec![sine, x]);
        let root = m.call(b, unary, vec![root, two]);
        for v in [x, product, sine, root] {
            assert_eq!(m.finite_below(v, DEPTH), None);
        }
        assert_eq!(m.legacy_form(x, y), Legacy::Compared);
        assert_eq!(m.legacy_form(x, x), Legacy::Square);
    }

    #[test]
    fn clamped_values_and_counts_are_finite() {
        let Kit { mut m, b, unary, binary, any: [x, y] } = kit();
        let (i32t, f32t) = (m.int(32), m.float());
        let [saturate, max, min] = [7, 35, 36].map(|k| m.i32(k));
        let [low, high] = [-4.0f32, 9.0].map(|k| m.f32(k.to_bits()));
        let infinity = m.f32(f32::INFINITY.to_bits());
        let held = m.call(b, unary, vec![saturate, x]);
        let raised = m.call(b, binary, vec![max, x, low]);
        let clamped = m.call(b, binary, vec![min, raised, high]);
        // As a register holds it: through an integer.
        let bits = m.cast(b, Cast::Bitcast, raised, i32t);
        let again = m.cast(b, Cast::Bitcast, bits, f32t);
        let through = m.call(b, binary, vec![min, high, again]);
        let open = m.call(b, binary, vec![min, raised, infinity]);
        let count = m.cast(b, Cast::Bitcast, x, i32t);
        let count = m.cast(b, Cast::UiToFp, count, f32t);
        assert_eq!(m.finite_below(held, DEPTH), Some(0));
        assert_eq!(m.finite_below(clamped, DEPTH), Some(4));
        assert_eq!(m.finite_below(through, DEPTH), Some(4));
        assert_eq!(m.finite_below(count, DEPTH), Some(32));
        assert_eq!(m.finite_below(raised, DEPTH), None, "no upper bound");
        assert_eq!(m.finite_below(open, DEPTH), None, "an infinity is none");
        assert_eq!(m.legacy_form(held, count), Legacy::Plain);
        assert_eq!(m.legacy_form(y, clamped), Legacy::Compared);
        assert_eq!(m.legacy_form(clamped, y), Legacy::Compared);
    }

    #[test]
    fn a_product_that_can_overflow_is_not_finite() {
        let Kit { mut m, b, .. } = kit();
        let (i32t, f32t) = (m.int(32), m.float());
        let one = m.i32(1);
        let count = m.bin(b, Bin::Add, one, one);
        assert_eq!(m.type_of(count), i32t);
        let mut v = m.cast(b, Cast::UiToFp, count, f32t);
        let mut finite = Vec::new();
        for _ in 0..3 {
            finite.push(m.finite_below(v, DEPTH));
            v = m.bin(b, Bin::Mul, v, v);
        }
        assert_eq!(finite, [Some(32), Some(64), None]);
    }

    /// The forms on numbers: the same bits as the rule, for every pair they are used for.
    #[test]
    fn every_form_gives_the_bits_of_the_rule() {
        let rule = |a: f32, b: f32| if a == 0.0 || b == 0.0 { 0.0 } else { a * b };
        let bits = |x: f32| if x.is_nan() { None } else { Some(x.to_bits()) };
        let values = [
            0.0f32, -0.0, 1.0, -1.0, 0.25, -3.5, 1e30, -1e30, 1e-30, f32::MAX, f32::MIN_POSITIVE,
            f32::INFINITY, f32::NEG_INFINITY, f32::NAN,
        ];
        for a in values {
            for b in values {
                let want = bits(rule(a, b));
                if (a.is_finite() && b.is_finite()) || a.is_normal() {
                    assert_eq!(bits(a * b + 0.0), want, "plain {a} {b}");
                }
            }
            assert_eq!(bits(a * a), bits(rule(a, a)), "square {a}");
        }
    }

    #[test]
    fn constants_choose_the_form() {
        let Kit { mut m, any: [x, _], .. } = kit();
        let [zero, minus, two, tiny, infinity] =
            [0.0f32, -0.0, 2.0, 1e-40, f32::INFINITY].map(|k| m.f32(k.to_bits()));
        assert_eq!(m.legacy_form(x, zero), Legacy::Zero);
        assert_eq!(m.legacy_form(minus, x), Legacy::Zero);
        assert_eq!(m.legacy_form(two, x), Legacy::Plain);
        assert_eq!(m.legacy_form(x, tiny), Legacy::Compared, "a denormal may count as zero");
        assert_eq!(m.legacy_form(x, infinity), Legacy::Compared);
    }
}
