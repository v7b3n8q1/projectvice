// Copyright (C) 2026 the Coroq contributors.
// SPDX-License-Identifier: GPL-3.0-or-later
//! One place for a value several branches make. The console's own compiler copied code into
//! every branch; [`super::REUSE`] only shares a value with the blocks below the one that made
//! it. Here each value first goes up to where its operands are made, equal ones become one,
//! and that one goes down again to the last block above all its readers (never into a loop it
//! was not in). Kept only where at least [`ENOUGH`] instructions and [`SHARE`] percent of the
//! program go; every other program stays as it was.
//!
//! Taken from Coroq (`bitcode/opt/place.rs`); changed for this translator (2026).

use super::{Effect, Module, Op, OptConfig, REUSE, Term, Tree, V, for_each_operand};

/// The least part of a program, in percent, that must go for the change to be kept.
const SHARE: usize = 20;
/// The least number of instructions that must go for the change to be kept.
const ENOUGH: usize = 3000;

#[derive(Clone, Default)]
struct Readers {
    insts: Vec<u32>,
    ends: Vec<usize>,
    other_lanes: bool,
}

impl Module {
    /// Makes the values several branches need once, where that shortens the program enough.
    pub(crate) fn place_values(&mut self, passes: u32) -> bool {
        self.place_values_from(passes, ENOUGH)
    }

    fn place_values_from(&mut self, passes: u32, enough: usize) -> bool {
        let before = self.count_live();
        if passes & REUSE == 0 || before < enough {
            return false;
        }
        let cfg = self.opt_config_for(passes, crate::emit::by_hash::current_opt_profile());
        let mut placed = self.clone();
        if !placed.move_values(cfg) {
            return false;
        }
        let shared = before.saturating_sub(placed.count_live());
        if shared < enough || shared * 100 < before * SHARE {
            return false;
        }
        placed.merge(passes, cfg);
        placed.drop_dead();
        *self = placed;
        true
    }

    fn count_live(&self) -> usize {
        let reached = self.reached();
        let live = self.live_insts(&self.effects(), &reached);
        let bodies = self.blocks.iter().zip(&reached).filter(|(_, reached)| **reached);
        bodies.flat_map(|(block, _)| &block.body).filter(|&&i| live[i as usize]).count()
    }

    fn move_values(&mut self, cfg: OptConfig) -> bool {
        if self.blocks.is_empty() {
            return false;
        }
        let tree = self.dominator_tree();
        let mut loops = vec![0u64; self.blocks.len()];
        for (k, lp) in self.natural_loops(&tree).iter().enumerate() {
            if k as u32 == u64::BITS {
                return false;
            }
            for (held, _) in loops.iter_mut().zip(&lp.inside).filter(|(_, inside)| **inside) {
                *held |= 1 << k;
            }
        }
        let raised = self.raise_values(&tree, &loops);
        if raised {
            self.merge(REUSE, cfg);
        }
        self.lower_values(&tree, &loops) || raised
    }

    fn placeable(&self, tree: &Tree) -> Vec<bool> {
        let effects = self.effects();
        let mut free = vec![false; self.insts.len()];
        for &i in tree.order.iter().flat_map(|&b| &self.blocks[b].body) {
            free[i as usize] = self.runs_anywhere(&effects, i);
        }
        free
    }

    fn made_in(&self, tree: &Tree) -> Vec<usize> {
        let mut made = vec![usize::MAX; self.insts.len()];
        for &b in &tree.order {
            for &i in self.blocks[b].phis.iter().chain(&self.blocks[b].body) {
                made[i as usize] = b;
            }
        }
        made
    }

    fn raise_values(&mut self, tree: &Tree, loops: &[u64]) -> bool {
        let free = self.placeable(tree);
        let mut made = self.made_in(tree);
        let mut moved = false;
        for &b in &tree.order[1..] {
            let body = std::mem::take(&mut self.blocks[b].body);
            let mut kept = Vec::with_capacity(body.len());
            for i in body {
                let mut to: Option<usize> = None;
                let mut known = free[i as usize];
                for_each_operand(&self.insts[i as usize].op, |v| {
                    if let V::Inst(j) = v {
                        let at = made[j as usize];
                        known &= at != usize::MAX;
                        if known && to.is_none_or(|to| tree.depth[at] > tree.depth[to]) {
                            to = Some(at);
                        }
                    }
                });
                match to {
                    Some(to) if known && to != b && loops[to] & !loops[b] == 0 => {
                        made[i as usize] = to;
                        self.blocks[to].body.push(i);
                        moved = true;
                    }
                    _ => kept.push(i),
                }
            }
            self.blocks[b].body = kept;
        }
        moved
    }

    fn reads_its_lane(&self, effects: &[Effect], f: u32, args: &[V]) -> bool {
        let name = self.funcs[f as usize].name.strip_prefix("dx.op.").unwrap_or_default();
        match name.split('.').next().unwrap_or_default() {
            "" | "calculateLOD" | "quadOp" | "quadReadLaneAt" => false,
            "sample" | "sampleBias" | "sampleCmp" | "sampleCmpBias" => false,
            "waveReadLaneFirst" | "waveActiveOp" | "waveActiveBit" | "waveActiveAllEqual" | "waveActiveBallot"
            | "waveAllTrue" | "waveAnyTrue" | "waveAllOp" | "wavePrefixOp" => true,
            _ => effects[f as usize] != Effect::Lanes && !self.is_derivative(f, args),
        }
    }

    fn who_reads(&self, tree: &Tree) -> Vec<Readers> {
        let effects = self.effects();
        let mut readers = vec![Readers::default(); self.insts.len()];
        for &b in &tree.order {
            for &p in &self.blocks[b].phis {
                if let Op::Phi(incoming) = &self.insts[p as usize].op {
                    for &(v, from) in incoming {
                        if let V::Inst(j) = v
                            && tree.idom[from] != usize::MAX
                        {
                            readers[j as usize].ends.push(from);
                        }
                    }
                }
            }
            for &i in &self.blocks[b].body {
                let op = &self.insts[i as usize].op;
                let other_lanes = matches!(op, Op::Call(f, args) if !self.reads_its_lane(&effects, *f, args));
                for_each_operand(op, |v| {
                    if let V::Inst(j) = v {
                        readers[j as usize].insts.push(i);
                        readers[j as usize].other_lanes |= other_lanes;
                    }
                });
            }
            if let Some(Term::CondBr(V::Inst(c), ..)) = self.blocks[b].term {
                readers[c as usize].ends.push(b);
            }
        }
        readers
    }

    fn lower_values(&mut self, tree: &Tree, loops: &[u64]) -> bool {
        let free = self.placeable(tree);
        let readers = self.who_reads(tree);
        let mut made = self.made_in(tree);
        let mut moved = false;
        for &b in tree.order.iter().rev() {
            let body = std::mem::take(&mut self.blocks[b].body);
            let mut kept = Vec::with_capacity(body.len());
            for &i in body.iter().rev() {
                let to = if free[i as usize] {
                    lowest(tree, loops, b, &readers[i as usize], &made)
                } else {
                    b
                };
                if to == b {
                    kept.push(i);
                } else {
                    made[i as usize] = to;
                    self.blocks[to].body.insert(0, i);
                    moved = true;
                }
            }
            kept.reverse();
            self.blocks[b].body = kept;
        }
        moved
    }
}

fn lowest(tree: &Tree, loops: &[u64], from: usize, readers: &Readers, made: &[usize]) -> usize {
    let mut blocks = readers.insts.iter().map(|&r| made[r as usize]).chain(readers.ends.iter().copied());
    let Some(first) = blocks.next().filter(|_| !readers.other_lanes) else {
        return from;
    };
    let mut at = first;
    for b in blocks {
        at = tree.common(at, b);
    }
    let mut best = at;
    while at != from {
        at = tree.idom[at];
        if loops[at].count_ones() < loops[best].count_ones() {
            best = at;
        }
    }
    if loops[best] & !loops[from] == 0 { best } else { from }
}

#[cfg(test)]
mod tests {
    use super::super::pr3145_tests::{Kit, inputs_of, kit, run};
    use super::super::{Bin, CseScope, DescMode, LicmMode, MODULE, OptConfig, SinkRematMode};
    use crate::emit::bitcode::{Module, Term, V, pred};

    const CFG: OptConfig = OptConfig {
        cse: CseScope::AllCrossBlock,
        dom_loads: false,
        hoist_heap_handles: false,
        licm: LicmMode::None,
        descriptors: DescMode::None,
        sink_remat: SinkRematMode::None,
        wide_shifted_loads: false,
    };

    /// Two sides of a branch that make the same `wide` squares and store them, inside a loop.
    fn twice(wide: u32) -> (Module, [V; 2], [usize; 5]) {
        let Kit { mut m, b, reads, writes, .. } = kit();
        let i32t = m.int(32);
        let [head, left, right, latch, exit] = [(); 5].map(|_| m.new_block());
        let [zero, one, three] = [0, 1, 3].map(|k| m.i32(k));
        let x = m.call(b, reads, vec![zero, one]);
        m.terminate(b, Term::Br(head));
        let i = m.phi(head, i32t);
        let low = m.bin(head, Bin::And, i, one);
        let odd = m.cmp(head, pred::NE, low, zero);
        m.terminate(head, Term::CondBr(odd, right, left));
        let plus = [left, right].map(|side| {
            let plus = m.bin(side, Bin::Add, x, three);
            for n in 0..wide {
                let step = m.i32(n + 5);
                let sum = m.bin(side, Bin::Add, x, step);
                let square = m.bin(side, Bin::Mul, sum, sum);
                m.call(side, writes, vec![step, square]);
            }
            m.call(side, writes, vec![zero, plus]);
            m.terminate(side, Term::Br(latch));
            plus
        });
        let next = m.bin(latch, Bin::Add, i, one);
        let more = m.cmp(latch, pred::IULT, next, three);
        m.terminate(latch, Term::CondBr(more, head, exit));
        m.set_phi(i, vec![(zero, b), (next, latch)]);
        m.call(exit, writes, vec![one, i]);
        m.terminate(exit, Term::Ret);
        (m, plus, [head, left, right, latch, exit])
    }

    fn home(m: &Module, v: V) -> Option<usize> {
        let V::Inst(i) = v else { return None };
        m.blocks.iter().position(|b| b.body.contains(&i))
    }

    #[test]
    fn a_value_two_sides_make_is_made_once_above_them() {
        let (mut m, plus, blocks) = twice(0);
        assert!(m.move_values(CFG));
        m.drop_dead();
        let mut homes = plus.map(|v| home(&m, v));
        homes.sort();
        assert_eq!(homes[0], None, "one of the two is gone");
        assert!(homes[1].is_some_and(|at| !blocks[1..3].contains(&at)), "the other is above both");
    }

    #[test]
    fn placing_changes_nothing_a_program_stores() {
        for wide in [0, 1, 8] {
            let (plain, ..) = twice(wide);
            let (mut placed, ..) = twice(wide);
            placed.place_values_from(MODULE, 0);
            for inputs in inputs_of(u64::from(wide) + 1) {
                assert_eq!(run(&plain, &inputs), run(&placed, &inputs), "{wide}");
            }
            placed.write();
        }
    }

    #[test]
    fn a_program_that_shares_too_little_stays_as_it_was() {
        let (mut m, ..) = twice(8);
        assert!(!m.place_values(MODULE), "a small program is not looked at");
        assert!(!m.place_values_from(MODULE, 1000));
        assert_eq!(m.write(), twice(8).0.write());
    }

    #[test]
    fn placing_random_programs_keeps_what_they_store() {
        for seed in 1..=300u64 {
            let plain = super::super::pr3145_tests::random_program(seed);
            let mut placed = super::super::pr3145_tests::random_program(seed);
            placed.move_values(CFG);
            placed.drop_dead();
            for inputs in inputs_of(seed) {
                assert_eq!(run(&plain, &inputs), run(&placed, &inputs), "seed {seed}");
            }
        }
    }
}
