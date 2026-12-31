//! One texture on the card for loaded textures of the same bytes.
//!
//! The title loads the same texture with several resources (a wall's with every building that has the wall). A streamed
//! one is named by its file and shared (`crate::mips`, "Kept textures"); a loaded one has no such name, so each of its
//! handles had a texture of its own. Here it is named by what it is: its description and the hash of its bytes.
//!
//! A handle takes another's texture only where that one's upload is behind every list ([`Hosted::settled`]) and the
//! title cannot make a view that writes it (no target, depth or unordered access use). Nothing here keeps a texture:
//! it goes with the last handle that shows it.
//!
//! The bytes are hashed whole where the texture is detiled, on the worker's thread. The thread that places a texture
//! hashes them only when one of the same description, size and three samples stands already.
//!
//! The idea is a proposal's to PengVIn (patch 88f94ed by voiceovarian, GPL-3.0-or-later: 118 to 513 MB less in its
//! author's runs, on an NVIDIA card); the code is ours. `LARP_SAME_TEXTURES=0`: every handle has its own, as before.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, OnceLock, Weak};

pub(super) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| crate::enabled_by_default("LARP_SAME_TEXTURES"))
}

/// Smaller ones save less than the look at them costs.
pub(super) const LEAST: u64 = 16 << 10;

/// The hash of a texture's bytes.
pub(super) type Whole = [u8; 32];

pub(super) fn whole(bytes: &[u8]) -> Whole {
    *blake3::hash(bytes).as_bytes()
}

/// What tells most textures apart at a glance: description, size and three samples of the bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct Glance {
    key: [u32; 14],
    size: u64,
    samples: u64,
}

impl Glance {
    pub(super) fn of(key: [u32; 14], bytes: &[u8]) -> Self {
        const SAMPLE: usize = 64;
        let mut h = std::collections::hash_map::DefaultHasher::new();
        let last = bytes.len().saturating_sub(SAMPLE);
        for from in [0, last / 2, last] {
            bytes[from..bytes.len().min(from + SAMPLE)].hash(&mut h);
        }
        Self { key, size: bytes.len() as u64, samples: h.finish() }
    }
}

/// The textures that may be taken by another handle, by what they are.
pub(super) struct Same<T> {
    by: HashMap<Glance, Vec<(Whole, Weak<T>)>>,
    entries: usize,
    /// The entries at which those gone are next swept out.
    sweep_at: usize,
}

impl<T> Default for Same<T> {
    fn default() -> Self {
        Self { by: HashMap::new(), entries: 0, sweep_at: 1024 }
    }
}

impl<T> Same<T> {
    /// Whether one that looks the same still stands: whether hashing the bytes is worth it.
    pub(super) fn looks_known(&self, glance: &Glance) -> bool {
        self.by.get(glance).is_some_and(|v| v.iter().any(|(_, t)| t.strong_count() > 0))
    }

    /// The texture of these bytes, if it stands and is `usable`.
    pub(super) fn find(&self, glance: &Glance, whole: &Whole, usable: impl Fn(&T) -> bool) -> Option<Arc<T>> {
        let of = self.by.get(glance)?;
        of.iter().filter(|(w, _)| w == whole).find_map(|(_, t)| t.upgrade().filter(|t| usable(t)))
    }

    /// `texture` is of these bytes from now on: the one a later handle takes.
    pub(super) fn enter(&mut self, glance: Glance, whole: Whole, texture: &Arc<T>) {
        let of = self.by.entry(glance).or_default();
        match of.iter_mut().find(|(w, _)| *w == whole) {
            Some(entry) => entry.1 = Arc::downgrade(texture),
            None => {
                of.push((whole, Arc::downgrade(texture)));
                self.entries += 1;
            }
        }
        if self.entries >= self.sweep_at {
            self.by.retain(|_, of| {
                of.retain(|(_, t)| t.strong_count() > 0);
                !of.is_empty()
            });
            self.entries = self.by.values().map(Vec::len).sum();
            self.sweep_at = (self.entries * 2).max(1024);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(bytes: &[u8]) -> (Glance, Whole) {
        (Glance::of([7; 14], bytes), whole(bytes))
    }

    #[test]
    fn the_same_bytes_are_one_texture_while_it_stands() {
        let bytes = vec![3u8; 40_000];
        let (glance, hash) = named(&bytes);
        let mut same = Same::default();
        assert!(!same.looks_known(&glance));
        let first = Arc::new(1);
        same.enter(glance, hash, &first);
        assert!(same.looks_known(&glance));
        assert!(Arc::ptr_eq(&same.find(&glance, &hash, |_| true).unwrap(), &first));
        assert!(same.find(&glance, &hash, |_| false).is_none(), "its upload is still on the way");
        drop(first);
        assert!(!same.looks_known(&glance), "nothing here keeps it");
        assert!(same.find(&glance, &hash, |_| true).is_none());
    }

    #[test]
    fn one_other_byte_or_description_is_another_texture() {
        let mut bytes = vec![3u8; 40_000];
        let (glance, hash) = named(&bytes);
        let mut same = Same::default();
        let first = Arc::new(1);
        same.enter(glance, hash, &first);
        // Between the samples: it looks the same and is not.
        bytes[9_000] = 4;
        let (alike, other) = named(&bytes);
        assert_eq!(alike, glance);
        assert!(same.find(&alike, &other, |_| true).is_none());
        let second = Arc::new(2);
        same.enter(alike, other, &second);
        assert_eq!(*same.find(&glance, &hash, |_| true).unwrap(), 1);
        assert_eq!(*same.find(&glance, &other, |_| true).unwrap(), 2);
        assert_ne!(Glance::of([8; 14], &bytes), alike);
        assert_ne!(Glance::of([7; 14], &bytes[1..]), alike);
        // Too short for three samples apart.
        assert_ne!(Glance::of([7; 14], &[1]), Glance::of([7; 14], &[2]));
        assert_eq!(Glance::of([7; 14], &[]), Glance::of([7; 14], &[]));
    }

    #[test]
    fn a_moved_texture_takes_its_place_and_those_gone_are_swept_out() {
        let (glance, hash) = named(&[5; 500]);
        let mut same = Same::default();
        let (old, new) = (Arc::new(1), Arc::new(2));
        same.enter(glance, hash, &old);
        same.enter(glance, hash, &new);
        assert_eq!((same.entries, *same.find(&glance, &hash, |_| true).unwrap()), (1, 2));
        for i in 0..5000u32 {
            let (glance, hash) = named(&i.to_le_bytes());
            same.enter(glance, hash, &Arc::new(i));
        }
        assert!(same.entries < 1100, "{}", same.entries);
        assert_eq!(*same.find(&glance, &hash, |_| true).unwrap(), 2);
    }
}
