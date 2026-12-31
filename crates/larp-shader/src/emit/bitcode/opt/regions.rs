// Copyright (C) 2026 the Coroq contributors.
// SPDX-License-Identifier: GPL-3.0-or-later
//! What [`super::nests`] and [`super::place`] ask of the graph: its natural loops and the
//! blocks every way on goes through. Taken from Coroq's `licm.rs`, `guard_joins.rs` and
//! `flow.rs`; changed for this translator (2026).

use std::collections::HashSet;

use super::{Bin, Cast, Effect, Module, Op, Tree, V, successors};

/// A natural loop: its header and, per block, whether the loop holds it.
pub(super) struct Loop {
    pub(super) header: usize,
    pub(super) inside: Vec<bool>,
    size: usize,
}

/// Whether a `dx.op` call only computes: no memory, no other lane, no derivative.
fn arithmetic(name: &str, code: Option<i64>) -> bool {
    let Some(rest) = name.strip_prefix("dx.op.") else {
        return false;
    };
    let known = matches!(
        rest.split('.').next().unwrap_or_default(),
        "unary"
            | "binary"
            | "tertiary"
            | "quaternary"
            | "isSpecialFloat"
            | "unaryBits"
            | "binaryWithTwoOuts"
            | "binaryWithCarryOrBorrow"
            | "dot2"
            | "dot3"
            | "dot4"
            | "makeDouble"
            | "splitDouble"
            | "legacyF32ToF16"
            | "legacyF16ToF32"
    );
    // (83 to 86, the derivatives, read the other lanes of the quad.)
    known && matches!(code, Some(6..=42 | 44..=56 | 101 | 102 | 130 | 131))
}

impl Module {
    /// The natural loops, one per header, the smallest first.
    pub(super) fn natural_loops(&self, tree: &Tree) -> Vec<Loop> {
        let mut loops = Vec::new();
        for &h in &tree.order {
            if h == 0 {
                continue;
            }
            let mut stack: Vec<usize> =
                tree.preds[h].iter().copied().filter(|&p| Self::dominates(&tree.idom, h, p)).collect();
            if stack.is_empty() {
                continue;
            }
            let mut inside = vec![false; self.blocks.len()];
            inside[h] = true;
            while let Some(x) = stack.pop() {
                if !inside[x] {
                    inside[x] = true;
                    stack.extend(tree.preds[x].iter().copied());
                }
            }
            let size = inside.iter().filter(|&&x| x).count();
            loops.push(Loop { header: h, inside, size });
        }
        loops.sort_by_key(|l| (l.size, l.header));
        loops
    }

    /// Per block, the first block after it on every way to the end, the edges `cut` left out
    /// (`blocks.len()`: the end itself).
    pub(super) fn post_dominators_without(&self, tree: &Tree, cut: &HashSet<(usize, usize)>) -> Vec<usize> {
        let exit = self.blocks.len();
        let mut reverse = vec![Vec::new(); exit + 1];
        let mut forward = vec![Vec::new(); exit + 1];
        for &b in &tree.order {
            for &s in successors(self.blocks[b].term).iter().filter(|&&s| !cut.contains(&(b, s))) {
                reverse[s].push(b);
                forward[b].push(s);
            }
            if forward[b].is_empty() {
                reverse[exit].push(b);
                forward[b].push(exit);
            }
        }
        let mut seen = vec![false; exit + 1];
        let mut order = reverse_postorder(&reverse, exit, &mut seen);
        let stuck: Vec<usize> = tree.order.iter().copied().filter(|&b| !seen[b]).collect();
        if !stuck.is_empty() {
            for b in stuck {
                reverse[exit].push(b);
                forward[b].push(exit);
            }
            seen.fill(false);
            order = reverse_postorder(&reverse, exit, &mut seen);
        }
        immediate_dominators(&order, &forward)
    }

    /// Whether instruction `i` may run on ways where it did not: it has no effect, traps on
    /// nothing, and depends on its operands alone.
    pub(super) fn runs_anywhere(&self, effects: &[Effect], i: u32) -> bool {
        match &self.insts[i as usize].op {
            Op::Bin(op, ..) => {
                self.int_bits(self.insts[i as usize].ty).is_none()
                    || !matches!(op, Bin::UDiv | Bin::SDiv | Bin::URem)
            }
            Op::Cast(op, _) => !matches!(op, Cast::FpToUi | Cast::FpToSi),
            Op::Cmp(..) | Op::Select(..) | Op::Extract(..) => true,
            Op::Call(f, args) => {
                effects[*f as usize] == Effect::Pure
                    && arithmetic(
                        &self.funcs[*f as usize].name,
                        args.first().and_then(|&a| self.int_value(a)),
                    )
            }
            _ => false,
        }
    }

    /// Whether the call is a derivative (it reads its operand in the other lanes of the quad).
    pub(super) fn is_derivative(&self, f: u32, args: &[V]) -> bool {
        self.funcs[f as usize].name.starts_with("dx.op.unary.")
            && args.first().and_then(|&v| self.int_value(v)).is_some_and(|code| matches!(code, 83..=86))
    }
}

fn reverse_postorder(succ: &[Vec<usize>], root: usize, seen: &mut [bool]) -> Vec<usize> {
    let mut stack = vec![(root, 0)];
    let mut order = Vec::new();
    seen[root] = true;
    while let Some((b, next)) = stack.last_mut() {
        if let Some(&s) = succ[*b].get(*next) {
            *next += 1;
            if !std::mem::replace(&mut seen[s], true) {
                stack.push((s, 0));
            }
        } else {
            order.push(*b);
            stack.pop();
        }
    }
    order.reverse();
    order
}

fn immediate_dominators(order: &[usize], preds: &[Vec<usize>]) -> Vec<usize> {
    let mut number = vec![usize::MAX; preds.len()];
    for (rank, &b) in order.iter().enumerate() {
        number[b] = rank;
    }
    let mut idom = vec![usize::MAX; preds.len()];
    idom[order[0]] = order[0];
    loop {
        let mut changed = false;
        for &b in &order[1..] {
            let mut known = preds[b].iter().copied().filter(|&p| idom[p] != usize::MAX);
            let Some(mut common) = known.next() else {
                continue;
            };
            for mut other in known {
                while common != other {
                    if number[common] > number[other] {
                        common = idom[common];
                    } else {
                        other = idom[other];
                    }
                }
            }
            changed |= std::mem::replace(&mut idom[b], common) != common;
        }
        if !changed {
            return idom;
        }
    }
}
