//! The card's memory as one budget for the whole layer: what the system
//! allows, what the layer aims to stay under, and what each pool may be
//! asked to give up for it.
//!
//! The system accounts a budget of the card's own memory to the process and
//! does not refuse what goes past it: it moves the excess to the PC's
//! memory, the card then reads it from there, and frames take seconds until
//! the device is removed (two release runs on a card with a budget of
//! 7.1 GB, as a Series S: 11.8 and 13.6 GB in use at the removal). Nothing
//! of the title's sizes itself by the host's card (its budgets are constants
//! by console), so the bound is the layer's to keep. `crate::hostmem` is
//! the account of what each pool holds; this module is what is done with it.
//!
//! **The figures.** The system's budget and use ([`figures`]) are asked once
//! a frame and held: every reader in a frame goes by the same figures, and
//! a copy made on a title thread costs no call into the system. The launch
//! may name a lower budget (`larp run --card-budget`, [`ask`]): for a
//! card other programs share, and for a run on a large card that is to
//! behave as a small one.
//!
//! **The target** is the budget less a margin ([`Figures::target`]): the
//! system's budget moves by hundreds of MB while a title runs, and what no
//! pool names (the runtime's and the driver's own) grows with it. The layer
//! aims to keep the use at or under the target.
//!
//! **The classes.** A pool is of one class ([`Class`]), which says what is
//! done with it when the use nears the target, in this order:
//! - a cache is dropped (the kept mip textures, `crate::mips` `Store::trim`;
//!   free space of the layer's heaps);
//! - what can be placed in the PC's memory instead is placed there
//!   ([`may_place`], asked when a copy is made);
//! - the title's own demand is left to the title, which bounds it by its
//!   stream budget: that budget stepped down while the world ran had the
//!   title retry refused loads tens of thousands of times a frame and shed
//!   slowly, so nothing here moves it; the player can ask for coarser
//!   streamed textures (the texture detail, [`ask_texture_drop`]), and the
//!   streaming pressure ([`Pressure`]) thins far textures first while the
//!   pool refuses or the card is past its target, which the title then
//!   streams by its own level choice;
//! - the rest is required and is never refused.
//!
//! What was given up is counted in every build and said with the account's
//! line ([`line`]).

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

use crate::hostmem::Pool;

pub(crate) mod placeline;

/// What may be done with a pool's memory when the use nears the target
/// (module comment), in the order it is done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub(crate) enum Class {
    /// Held to save work, made again from what the title or the layer still
    /// has: dropped first.
    Cache = 0,
    /// On the card for speed, with a variant in the PC's memory.
    Placeable,
    /// What the title streams, bounded by its own stream budget.
    TitleDemand,
    /// What the title's frame cannot do without.
    Required,
}

/// Every class, in [`Class`]'s order, with its name in the line.
pub(crate) const CLASSES: [(Class, &str); 4] = [
    (Class::Cache, "cache"),
    (Class::Placeable, "placeable"),
    (Class::TitleDemand, "the title's streaming"),
    (Class::Required, "required"),
];

/// The class of `pool`'s memory on the card. The streamed textures are two
/// classes in one pool: the kept ones are a cache, counted apart by the
/// caller (`crate::mips::kept_bytes`).
pub(crate) fn class(pool: Pool) -> Class {
    match pool {
        Pool::Streamed | Pool::Geometry => Class::TitleDemand,
        Pool::Copies | Pool::Bind => Class::Placeable,
        Pool::Textures
        | Pool::FedHeap
        | Pool::RayTracing
        | Pool::FrameGen
        | Pool::Upscaler
        | Pool::Sharpen
        | Pool::RayReconstruction
        | Pool::Upload
        | Pool::ReadBack
        | Pool::Diagnostics
        | Pool::AliasPool => Class::Required,
    }
}

pub(crate) mod reserve;

/// The budget the launch asked for, in bytes; 0: the system's.
static ASKED: AtomicU64 = AtomicU64::new(0);

/// The launch names a budget of the card's memory (`larp run
/// --card-budget`), in bytes: it takes the place of the system's where it
/// is lower. Call before the title runs.
pub fn ask(budget: Option<u64>) {
    ASKED.store(budget.unwrap_or(0), Relaxed);
    if let Some(b) = budget {
        tracing::info!("card memory: budget {} MB (--card-budget); the lower of it and the system's holds", b >> 20);
    }
}

/// The launch's own budget, in bytes; 0: none.
pub(crate) fn asked_budget() -> u64 {
    ASKED.load(Relaxed)
}

/// What the layer leaves of the card for memory the system moved off it (`crate::vramprobe`), in bytes. The system's
/// count of the use has nothing of what is away, so a card that is over full looks as if it had room.
static HELD_BACK: AtomicU64 = AtomicU64::new(0);

/// From now on `bytes` of the card are left; how many were.
pub(crate) fn hold_back(bytes: u64) -> u64 {
    HELD_BACK.swap(bytes, Relaxed)
}

/// `LARP_ROOM_BACK=0`: room on the card is closed as it was up to 0.2.0. There, three things kept it closed with the
/// card's memory free: a repair held back up to 1 GB whether or not anything was still off the card
/// (`crate::vramprobe` `Watch::settled`), a full pool kept its textures thinned however much room the card had
/// ([`Sample::card_room`]), and what a repair brought back over the budget counted as a card too full
/// ([`brought_back`]).
pub(crate) fn room_back() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| crate::enabled_by_default("LARP_ROOM_BACK"))
}

/// Of the use, what a repair brought back past the target into memory that was free on the card
/// (`crate::cardfree`), in bytes, and when (`crate::host::now_ms`).
static BROUGHT: AtomicU64 = AtomicU64::new(0);
static BROUGHT_AT: AtomicU64 = AtomicU64::new(0);
/// How long the system's count may take to show what was brought back, in milliseconds.
const BROUGHT_SETTLES_MS: u64 = 2000;

/// The budget the layer goes by where the system's is `system`: that, or more where the card itself has it free
/// (`crate::cardfree`), and never more than the launch asked for.
fn budget_of(system: u64) -> u64 {
    let budget = crate::cardfree::lifted(system);
    let asked = ASKED.load(Relaxed);
    if asked == 0 { budget } else { budget.min(asked) }
}

/// A repair brought `bytes` back to the card, whose use was `used` under a budget of `system`. What of it lies past
/// the target is not taken for a card too full: it was the repair's own doing, and thinning the textures for it and
/// refusing them room would undo it.
pub(crate) fn brought_back(bytes: u64, used: u64, system: u64) {
    if !room_back() {
        return;
    }
    let target = Figures { budget: budget_of(system), system, used }.target();
    BROUGHT_AT.store(crate::host::now_ms(), Relaxed);
    BROUGHT.fetch_max((used + bytes).saturating_sub(target).min(BROUGHT.load(Relaxed) + bytes), Relaxed);
}

/// What of `brought` still counts with `used` in use and `target` to stay under: never more than lies past the
/// target, so it goes as the use does and does not come again.
fn still_brought(brought: u64, used: u64, target: u64) -> u64 {
    brought.min(used.saturating_sub(target))
}

/// The card's memory as the layer goes by it, in bytes.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Figures {
    /// The budget: the system's (or more, [`budget_of`]), or the launch's where that is lower.
    pub(crate) budget: u64,
    /// The system's own budget.
    pub(crate) system: u64,
    /// The card's own memory in use, by the system's count, without what a repair put past the target ([`brought_back`])
    /// and with what is left for memory off the card ([`hold_back`]).
    pub(crate) used: u64,
}

impl Figures {
    /// What the layer aims to stay under: the budget less a thirty-second
    /// of it, at least [`MARGIN_LEAST`].
    /// (LarpCity PR #5691.)
    pub(crate) fn target(&self) -> u64 {
        self.budget.saturating_sub((self.budget / 32).max(MARGIN_LEAST))
    }

    /// The free space the streamed textures' heaps are held at while the
    /// use is near the target (`crate::mips` `Store::trim`): what the
    /// textures of the next frames take with no heap made. A sixteenth of
    /// the budget, between [`RESERVE_LEAST`] and [`RESERVE_MOST`].
    pub(crate) fn reserve(&self) -> u64 {
        (self.budget / 16).clamp(RESERVE_LEAST, RESERVE_MOST)
    }
}

/// The least margin between the budget and the target. (A sixteenth of the
/// budget, at least 256 MB, held a 6 GB card at 4.7-4.8 GB of a budget of
/// 5226 MB that never moved, with streamed textures thinned for want of
/// room.)
/// (LarpCity PR #5691.)
const MARGIN_LEAST: u64 = 160 << 20;
/// The bounds of [`Figures::reserve`].
const RESERVE_LEAST: u64 = 256 << 20;
const RESERVE_MOST: u64 = 1 << 30;

/// How long figures are held when no frame begins (a load).
const HELD: Duration = Duration::from_millis(50);

/// The last look at the system: the frame and the time of it, what it
/// gave, and the bytes of the streamed textures' heaps then.
struct Look {
    frame: u64,
    at: Option<Instant>,
    figures: Option<Figures>,
    heaps: u64,
    placed: u64,
}

static LOOK: Mutex<Look> = Mutex::new(Look { frame: 0, at: None, figures: None, heaps: 0, placed: 0 });

/// Keep the sampled usage and texture heap size together with the bytes
/// admitted by [`may_place`] since that sample. Refresh on the first call
/// each frame or after [`HELD`] if no frame begins.
fn look() -> (Option<Figures>, u64, u64) {
    let mut l = LOOK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    refresh_look(&mut l);
    (l.figures, l.heaps, l.placed)
}

fn refresh_look(l: &mut Look) {
    let frame = crate::frame::current();
    if l.at.is_some_and(|at| l.frame == frame && at.elapsed() < HELD) {
        return;
    }
    l.figures = crate::host::host().and_then(|h| h.video_memory()).map(|[system, used, ..]| Figures {
        budget: budget_of(system),
        system,
        used,
    });
    if let Some(f) = &mut l.figures {
        let brought = BROUGHT.load(Relaxed);
        if brought != 0 {
            let still = still_brought(brought, f.used, f.target());
            if still < brought && crate::host::now_ms().saturating_sub(BROUGHT_AT.load(Relaxed)) > BROUGHT_SETTLES_MS {
                _ = BROUGHT.compare_exchange(brought, still, Relaxed, Relaxed);
            }
            f.used -= still;
        }
        f.used += HELD_BACK.load(Relaxed);
    }
    l.heaps = crate::texheap::bytes().map_or(0, |[heaps, _]| heaps);
    l.placed = 0;
    (l.frame, l.at) = (frame, Some(Instant::now()));
    add(LOOKS, 1);
    if l.figures.is_some_and(|f| f.used > f.target()) {
        add(LOOKS_OVER, 1);
    }
}

/// The card's memory as the layer goes by it this frame; `None`: the
/// system reports no figures.
pub(crate) fn figures() -> Option<Figures> {
    look().0
}

/// The texture detail the player asked for (`larp_game` `settings.rs`
/// `Target::TextureDetail`): how many levels below the title's choice every
/// streamed texture is asked for, 0 to 2. The title's own band choice is
/// replaced whole by one that takes this many bands off its answer
/// (`apps/larp` `hooks.rs` `stream_band`); the title then drops the
/// levels through its own jobs and sets its own views. Textures loaded
/// whole with their resource have no bands and keep every level.
static TEXTURE_DROP: AtomicU64 = AtomicU64::new(0);

/// Whether the title's band choice is the layer's (`stream_band` placed).
static TEXTURE_DROP_PLACED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The player's texture detail: `levels` below the title's choice.
pub fn ask_texture_drop(levels: u32) {
    let levels = levels.min(MOST_TEXTURE_DROP);
    if TEXTURE_DROP.swap(u64::from(levels), Relaxed) != u64::from(levels) {
        tracing::info!("card memory: streamed textures {levels} levels below the title's choice");
    }
}

/// The most levels [`ask_texture_drop`] takes: the bands are four, and the
/// coarsest stays.
const MOST_TEXTURE_DROP: u32 = 2;

/// The levels below the title's choice; read at every band the title
/// chooses.
pub fn texture_drop() -> u32 {
    TEXTURE_DROP.load(Relaxed) as u32
}

/// The levels below the title's choice for a texture the title put in
/// `band` (0 the coarsest, 3 the finest and nearest): the player's texture
/// detail, or the streaming pressure's where that asks for more
/// ([`Pressure`]). Called at every band the title chooses; the pressure is
/// stepped by the frame ([`pressure_tick`]), not here: the title chooses
/// bands only when it looks at a texture again, which may be seldom.
/// (LarpCity PR #5691.)
pub fn band_drop(band: u32) -> u32 {
    BAND_CALLS.fetch_add(1, Relaxed);
    texture_drop().max(adaptive_drop(PRESSURE_LEVEL.load(Relaxed) as u32, band))
}

/// Bands chosen since the start, for the pressure's periodic line.
static BAND_CALLS: AtomicU64 = AtomicU64::new(0);

/// The levels the streaming pressure `level` takes off a texture in `band`:
/// the farthest bands first, the nearest last, so what is in front of the
/// camera keeps its detail longest.
///
/// | level | bands 0-1 (far) | band 2 | band 3 (near) |
/// |-------|-----------------|--------|---------------|
/// | 0     | 0               | 0      | 0             |
/// | 1     | 1               | 0      | 0             |
/// | 2     | 1               | 1      | 0             |
/// | 3     | 2               | 1      | 1             |
/// | 4     | 2               | 2      | 2             |
/// (LarpCity PR #5691.)
pub(crate) fn adaptive_drop(level: u32, band: u32) -> u32 {
    let far = band <= 1;
    match level {
        0 => 0,
        1 => u32::from(far),
        2 => u32::from(band <= 2),
        3 => 1 + u32::from(far),
        _ => MOST_TEXTURE_DROP,
    }
}

/// How far the streaming pressure may thin textures (`LARP_TEXTURE_THINNING`), the player's choice between
/// detail and memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Thinning {
    /// Near the card's target already, and up to every texture past its budget.
    Auto,
    /// Only once the card is past its budget or the title's pool refuses, and never the nearest textures.
    Sharp,
    /// Never. Past its budget the card pages to system memory, which stutters.
    Off,
}

impl Thinning {
    fn parse(text: &str) -> Option<Thinning> {
        match text.trim().to_ascii_lowercase().as_str() {
            "" | "auto" | "1" | "on" => Some(Thinning::Auto),
            "sharp" => Some(Thinning::Sharp),
            "off" | "0" => Some(Thinning::Off),
            _ => None,
        }
    }

    /// The most [`Pressure::level`] it lets the pressure reach ([`adaptive_drop`]: the nearest band is whole
    /// up to 2).
    fn most(self) -> u32 {
        match self {
            Thinning::Auto => MOST_PRESSURE,
            Thinning::Sharp => CARD_OVER_MOST,
            Thinning::Off => 0,
        }
    }
}

fn thinning() -> Thinning {
    static MODE: std::sync::OnceLock<Thinning> = std::sync::OnceLock::new();
    *MODE.get_or_init(|| {
        let text = std::env::var("LARP_TEXTURE_THINNING").unwrap_or_default();
        let mode = Thinning::parse(&text).unwrap_or_else(|| {
            tracing::warn!(text, "LARP_TEXTURE_THINNING: expects auto, sharp or off; auto is used");
            Thinning::Auto
        });
        tracing::info!(?mode, "streaming pressure: textures thinned when the card's memory fills (LARP_TEXTURE_THINNING)");
        mode
    })
}

/// The streaming pressure: how far the streamed textures are thinned below
/// the title's choice, by distance ([`adaptive_drop`]), so the title's
/// streamed pool and the card hold what is near and needed now.
///
/// The title's streaming is sized for a console's memory. On a small card
/// its pool fills, and the title then retries the loads refused at the
/// pool's budget without end: tens of millions of refusals a minute, each
/// under its pager's lock, the CPU spent on them and the refused models
/// (roads, faces) and their lighting left out (#3080). Thinning far textures
/// gives that room back to what is near, which the title then streams by its
/// own jobs; its own priorities and prefetch by motion stay its own.
///
/// Stepped once a frame: up one level after [`RAISE_FRAMES`] frames in a row
/// with refusals at the pool's budget or the card's use past its target;
/// down one after a calm of [`LOWER_FRAMES`] frames (no refusals, the pool
/// under nine tenths of its budget, the card under its target), the calm
/// asked for doubling each time a lowering is undone soon after
/// ([`BOUNCE_FRAMES`]), up to [`MOST_BOUNCES`] doublings. A card with room
/// stays at level 0: nothing changes there.
/// (LarpCity PR #5691.)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Pressure {
    pub(crate) level: u32,
    /// Frames in a row under pressure, and calm.
    hot: u32,
    calm: u32,
    /// Lowerings undone soon after, which lengthen the calm asked for.
    bounces: u32,
    /// Frames since the last lowering (saturating).
    since_lower: u32,
}

/// One frame's figures for [`Pressure::step`].
/// (LarpCity PR #5691.)
#[derive(Debug, Clone, Copy)]
pub(crate) struct Sample {
    /// Hand-outs refused at the pool's budget or for room since the last step.
    pub(crate) refused: u64,
    /// The pool's use in thousandths of its budget.
    pub(crate) pool_milli: u64,
    /// The card's use is past the layer's target.
    pub(crate) card_over: bool,
    /// The card's use is past the system's VRAM budget (Windows paging risk).
    pub(crate) card_over_budget: bool,
    /// The card has [`ROOM_FOR_DETAIL`] under its target: a full pool may have more ([`crate::pager`] "The elastic
    /// budget"), so its being full is no reason to keep the textures thinned.
    pub(crate) card_room: bool,
}

/// Room under the target with which thinned textures get their detail back though the pool is full: more than one level
/// takes at once, so that it is not taken back at once.
const ROOM_FOR_DETAIL: u64 = 512 << 20;

pub(crate) const MOST_PRESSURE: u32 = 4;
/// The most the card past its target (but still within the OS budget) raises
/// the pressure to (far and middle bands thinned, the nearest whole).
const CARD_OVER_MOST: u32 = 2;
const RAISE_FRAMES: u32 = 8;
const LOWER_FRAMES: u32 = 450;
/// The calm asked for while the card has [`ROOM_FOR_DETAIL`], never doubled: what comes back fits. (With the doublings a
/// level took three minutes at 20 frames a second, and the textures stayed thinned with 1.4 GB of the card free.)
const LOWER_FRAMES_ROOM: u32 = 150;
const BOUNCE_FRAMES: u32 = 300;
const MOST_BOUNCES: u32 = 3;

impl Default for Pressure {
    fn default() -> Self {
        Self::NEW
    }
}

impl Pressure {
    /// At level 0, with no lowering behind it.
    const NEW: Pressure = Pressure { level: 0, hot: 0, calm: 0, bounces: 0, since_lower: u32::MAX };

    /// A texture waited past a heartbeat for the driver to page it in
    /// (`crate::residency`): the card is past its budget now, whatever its
    /// last figures said. The next [`step`](Self::step) under pressure
    /// raises at once instead of after [`RAISE_FRAMES`].
    pub(crate) fn paging_stalled(&mut self) {
        if self.level < MOST_PRESSURE {
            self.hot = self.hot.max(RAISE_FRAMES - 1);
        }
    }

    /// Steps by one frame's figures as `mode` lets it; the new level if it changed.
    fn step_as(&mut self, mut s: Sample, mode: Thinning) -> Option<u32> {
        if mode == Thinning::Sharp {
            // Near the target is not full yet.
            s.card_over = s.card_over_budget;
        }
        let pressed = s.refused > 0 || s.card_over || s.card_over_budget;
        if pressed && self.level >= mode.most() {
            self.hot = 0;
            self.calm = 0;
            return None;
        }
        self.step(s)
    }

    /// Steps by one frame's figures; the new level if it changed.
    pub(crate) fn step(&mut self, s: Sample) -> Option<u32> {
        self.since_lower = self.since_lower.saturating_add(1);
        // The card past its target (but under the OS budget) raises only to
        // CARD_OVER_MOST and holds there so near textures stay sharp. Once
        // VRAM use actually exceeds the OS budget (`card_over_budget`), paging
        // into system RAM causes multi-second hitches, so allow stepping all
        // the way to MOST_PRESSURE (even when the user already set 1 level down).
        let card_cap = if s.card_over_budget { MOST_PRESSURE } else { CARD_OVER_MOST };
        let card_pressed = (s.card_over || s.card_over_budget) && self.level < card_cap;
        let pressed = s.refused > 0 || card_pressed;
        if pressed {
            self.calm = 0;
            self.hot += 1;
            if self.hot >= RAISE_FRAMES && self.level < MOST_PRESSURE {
                self.hot = 0;
                if self.since_lower <= BOUNCE_FRAMES {
                    self.bounces = (self.bounces + 1).min(MOST_BOUNCES);
                }
                self.level += 1;
                return Some(self.level);
            }
            return None;
        }
        self.hot = 0;
        if (s.pool_milli >= 900 && !s.card_room) || ((s.card_over || s.card_over_budget) && self.level <= card_cap) {
            // Full but taking what it asks: hold.
            self.calm = 0;
            return None;
        }
        self.calm += 1;
        let calm = if s.card_room && crate::cardfree::real_room() { LOWER_FRAMES_ROOM } else { LOWER_FRAMES << self.bounces };
        if self.level > 0 && self.calm >= calm {
            self.calm = 0;
            self.level -= 1;
            self.since_lower = 0;
            if self.level == 0 {
                self.bounces = self.bounces.saturating_sub(1);
            }
            return Some(self.level);
        }
        None
    }
}

/// [`Pressure::level`], read at every band.
static PRESSURE_LEVEL: AtomicU64 = AtomicU64::new(0);
/// The frame the pressure was last stepped in.
static PRESSURE_FRAME: AtomicU64 = AtomicU64::new(u64::MAX);
/// The pressure and the refusal count at its last step.
static PRESSURE: Mutex<(Pressure, u64)> = Mutex::new((Pressure::NEW, 0));
/// [`crate::residency::paging_stalls`] at the last step.
static PAGING_SEEN: AtomicU64 = AtomicU64::new(0);
/// A paging stall was seen: the next trim of idle card heaps
/// (`crate::heaps::trim_idle_card_spare`) lets every empty one go at once.
static URGENT_TRIM: AtomicBool = AtomicBool::new(false);

/// Whether a paging stall asked for an urgent trim since the last call.
pub(crate) fn take_urgent_trim() -> bool {
    URGENT_TRIM.swap(false, Relaxed)
}

/// Whether a new paging stall sheds VRAM now: the switch on
/// (`LARP_PAGING_SHED`) and the card at or past its target. A paging wait
/// past one beat also happens on a card with room (a burst of new textures
/// on a loading screen); there it changes nothing, since lowering back
/// takes hundreds of frames and the heaps let go would be made again.
fn sheds_for_stall(new_stall: bool, on: bool, card: Option<Figures>) -> bool {
    new_stall && on && card.is_some_and(|f| f.used >= f.target())
}

/// Steps the pressure once for the title's frame `frame`; called as the
/// frame begins (`crate::frame`). A second call for the same frame does
/// nothing.
/// (LarpCity PR #5691: compaction cadence hook.)
pub(crate) fn pressure_tick(frame: u64) {
    let last = PRESSURE_FRAME.load(Relaxed);
    if last == frame || PRESSURE_FRAME.compare_exchange(last, frame, Relaxed, Relaxed).is_err() {
        return;
    }
    crate::twinpages::tick();
    let Some((refused_total, used, budget)) = crate::pager::pressure_sample() else { return };
    let Ok(mut g) = PRESSURE.try_lock() else { return };
    let (p, seen) = &mut *g;
    let refused = refused_total.saturating_sub(*seen);
    *seen = refused_total;
    // Paging waits since the last step (`crate::residency`): shed VRAM now,
    // here, where no lock is held, and not in the wait (under the descriptor
    // heap's lock, and the submissions').
    let stalls = crate::residency::paging_stalls();
    let new_stall = stalls > PAGING_SEEN.swap(stalls, Relaxed);
    let card = figures();
    let paging_stalled = sheds_for_stall(new_stall, crate::perf_flags::paging_shed(), card);
    if paging_stalled {
        p.paging_stalled();
        URGENT_TRIM.store(true, Relaxed);
    }
    let card_over = paging_stalled || card.is_some_and(|f| f.used > f.target());
    let card_over_budget = paging_stalled || card.is_some_and(|f| f.used > f.budget);
    let pool_milli = if budget == 0 { 0 } else { (u128::from(used) * 1000 / u128::from(budget)) as u64 };
    if frame % SUMMARY_FRAMES == 0 {
        summary(p.level, used, budget, refused);
    }
    let card_room = room_back() && card.is_some_and(|f| f.used + ROOM_FOR_DETAIL <= f.target());
    let sample = Sample { refused, pool_milli, card_over, card_over_budget, card_room };
    let mode = thinning();
    let stepped = if mode == Thinning::Auto { p.step(sample) } else { p.step_as(sample, mode) };
    if let Some(level) = stepped {
        PRESSURE_LEVEL.store(u64::from(level), Relaxed);
        tracing::info!(
            level,
            pool_mb = used >> 20,
            budget_mb = budget >> 20,
            refused,
            card_over,
            card_over_budget,
            "streaming pressure: far streamed textures thinned to level {level} of {MOST_PRESSURE} (0: as the title \
             chooses); the nearest keep their detail longest"
        );
    }
    drop(g);
    // The pool's budget follows a new scene's demand while the card has room
    // (`crate::pager` "The elastic budget"), outside the pressure's lock.
    if let Some(f) = figures() {
        crate::pager::elastic_tick(f.used, texture_heap_room(), f.target());
    }
}

/// Free space in the texture heaps the pool's next textures are placed in,
/// less one heap (the allocator keeps one empty): room under the card's
/// target for the elastic budget (`crate::pager`).
/// (LarpCity PR #5691.)
fn texture_heap_room() -> u64 {
    crate::texheap::bytes().map_or(0, |[heaps, taken]| {
        heaps.saturating_sub(taken).saturating_sub(crate::texheap::block())
    })
}

/// Frames between two [`summary`] lines (about half a minute at 30).
const SUMMARY_FRAMES: u64 = 900;

/// The card's memory in one line, in every build: the use against the
/// budget and target, the streamed textures' heaps and what they hold, the
/// compaction (`crate::mips` `compact`), the pool and the pressure. The
/// figures a run on a small card is judged by.
/// (LarpCity PR #5691.)
fn summary(level: u32, pool: u64, pool_budget: u64, refused: u64) {
    let mb = |b: u64| b >> 20;
    let Some(f) = figures() else { return };
    let (heaps, taken) = crate::texheap::blocks()
        .zip(crate::texheap::bytes())
        .map_or((0, 0), |([_, pooled, all], [_, taken])| (pooled, taken.saturating_sub(all.saturating_sub(pooled))));
    let [moved, moved_bytes, dropped, no_room] = crate::mips::compacted();
    let a = crate::hostmem::now();
    let pools = a
        .largest(crate::hostmem::Place::Card)
        .iter()
        .map(|(pool, bytes)| format!("{pool:?} {}", mb(*bytes)))
        .collect::<Vec<_>>()
        .join(", ");
    let free = mb(a.free[crate::hostmem::Place::Card as usize]);
    // What only grows, said with the rest so a long run's lines show a
    // leak's size: the textures made for placed views (still mapped, and
    // unmapped ones a holder of their host copy keeps), the idle host
    // lists, and the process's own memory.
    let [placed, placed_hosted, placed_bytes] = crate::resource::placed_census();
    let [twins, twins_whole, twins_held, twins_kept, twins_lost] = crate::twinpages::figures();
    let [upscaler, generator] = crate::libmem::taken_mb();
    let [rt_asked, rt_same, rt_passed, rt_unread] = crate::rt::rehydrates_taken();
    let same = crate::mips::same_textures().unwrap_or_default();
    tracing::info!(
        twins,
        twins_whole_mb = twins_whole,
        twins_held_mb = twins_held,
        twins_kept,
        twins_lost,
        upscaler_took_mb = upscaler,
        generator_took_mb = generator,
        rt_asked,
        rt_same,
        rt_passed,
        rt_unread,
        placed_textures = placed,
        placed_hosted,
        placed_hosted_mb = mb(placed_bytes),
        placed_evicted_held = crate::resource::placed_evicted_held(),
        idle_lists = crate::list::idle_lists(),
        pooled_allocators = crate::allocators::pooled(),
        loose_windows = crate::shadow::loose_windows(),
        ram_mb = mb(crate::host::private_resident()),
        pools = %pools,
        free_in_layer_heaps_mb = free,
        card_mb = mb(f.used.saturating_sub(HELD_BACK.load(Relaxed))),
        over_by_repair_mb = BROUGHT.load(Relaxed) >> 20,
        same_textures = same[0],
        same_saved_mb = mb(same[1]),
        same_taken = same[2],
        same_taken_mb = mb(same[3]),
        held_back_mb = mb(HELD_BACK.load(Relaxed)),
        budget_mb = mb(f.budget),
        system_budget_mb = mb(f.system),
        card_to_spare_mb = ?crate::cardfree::to_spare().map(mb),
        target_mb = mb(f.target()),
        heaps_mb = mb(heaps),
        taken_mb = mb(taken),
        kept_mb = mb(crate::mips::kept_bytes()),
        moved,
        moved_mb = mb(moved_bytes),
        dropped,
        no_room,
        pool_mb = mb(pool),
        pool_budget_mb = mb(pool_budget),
        refused,
        level,
        // Copies of title memory shaders read over the bus for want of room on the card.
        windows_on_card_mb = mb(crate::shadow::MAPPED[0].load(Relaxed)),
        windows_left_out = crate::shadow::MAPPED[2].load(Relaxed),
        copies_left_out = LEFT_OUT[0].load(Relaxed),
        copies_left_out_mb = mb(LEFT_OUT[1].load(Relaxed)),
        // (Each host pipeline's code lies in the card's memory in no pool:
        // what the driver holds grows with them.)
        pipelines = { let [made, loaded, ..] = crate::pipeline::host_counts(); made + loaded },
        "card memory summary"
    );
}

/// The streaming pressure's level now, for the menu and the panel.
/// (LarpCity PR #5691.)
pub fn pressure_level() -> u32 {
    PRESSURE_LEVEL.load(Relaxed) as u32
}

/// The title's band choice is the layer's: [`ask_texture_drop`] reaches it.
pub fn texture_drop_placed() {
    TEXTURE_DROP_PLACED.store(true, Relaxed);
}

/// The texture detail's line for the menu: empty when it takes effect.
pub fn texture_drop_status() -> String {
    if TEXTURE_DROP_PLACED.load(Relaxed) {
        String::new()
    } else {
        "not in effect: the title's band choice is not the layer's on this build".to_owned()
    }
}

/// Include both heap growth and copies admitted since the last usage
/// sample. Without a sample, allow the texture heaps to grow.
pub(crate) fn may_grow(bytes: u64) -> bool {
    let (Some(f), at_look, placed) = look() else { return true };
    let placed = if crate::perf_flags::grow_counts_copies() { placed } else { 0 };
    let grown = crate::texheap::bytes().map_or(0, |[heaps, _]| heaps.saturating_sub(at_look));
    growth_fits(f, placed, grown, bytes)
}

fn growth_fits(f: Figures, placed: u64, grown: u64, bytes: u64) -> bool {
    u128::from(f.used) + u128::from(placed) + u128::from(grown) + u128::from(bytes) <= u128::from(f.target())
}

/// Whether a copy of title memory of `bytes` may be made in the card's
/// memory instead of the PC's (`crate::shadow`): with it the use stays
/// under four fifths of the budget ([`placement_cap`]). Copies are made as
/// the world loads, before its textures and targets are on the card: the
/// fifth is theirs.
/// With no figures, it may. What was allowed since the frame's look is
/// counted with the use: a load makes many copies between two looks.
pub(crate) fn may_place(bytes: u64) -> bool {
    let mut look = LOOK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    refresh_look(&mut look);
    let Some(f) = look.figures else { return true };
    if bytes > placement_room_since(f, look.placed, upscaler_on()) {
        LEFT_OUT[0].fetch_add(1, Relaxed);
        LEFT_OUT[1].fetch_add(bytes, Relaxed);
        return false;
    }
    look.placed += bytes;
    true
}

fn placement_room_since(f: Figures, placed: u64, upscaler: bool) -> u64 {
    placement_cap(f.budget, upscaler).saturating_sub(f.used.saturating_add(placed))
}

/// What the copies leave on a card under [`SHARE_UNDER`] for Ray
/// Reconstruction or frame generation, past the fifth: their own targets
/// and input copies, and what NGX and Streamline make for themselves, which
/// no pool names. An estimate, not a measurement: at a 1440p render the
/// guides are about 100 MB and frame generation's input copies 30 to 45 MB
/// a frame held, and the runtimes' own share is not reported.
const UPSCALER_ROOM: u64 = 512 << 20;

/// The use the copies placed on the card may bring the card's to: four
/// fifths of the budget, less [`UPSCALER_ROOM`] on a card under
/// [`SHARE_UNDER`] with Ray Reconstruction or frame generation on. A copy
/// past it is placed in the PC's memory, which costs reads over the bus;
/// past the budget the system pages and the device is removed.
fn placement_cap(budget: u64, upscaler: bool) -> u64 {
    if let Some(percent) = placement_asked() {
        return budget / 100 * percent;
    }
    let cap = budget / 10 * 8;
    if upscaler && budget < SHARE_UNDER { cap.saturating_sub(UPSCALER_ROOM) } else { cap }
}

/// `LARP_PLACE_PERCENT=<n>` (30 to 110): the use, in hundredths of the budget, copies may bring the card's to.
fn placement_asked() -> Option<u64> {
    static ASKED: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();
    *ASKED.get_or_init(|| {
        let n = std::env::var("LARP_PLACE_PERCENT").ok()?.trim().parse::<u64>().ok().filter(|n| (30..=110).contains(n));
        tracing::info!(percent = ?n, "card memory: the use copies of title memory may bring the card's to (LARP_PLACE_PERCENT)");
        n
    })
}

/// Copies refused a place on the card since the start, and their bytes ([`may_place`]).
static LEFT_OUT: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// Whether Ray Reconstruction, frame generation or neural rendering is on,
/// so takes card memory of its own ([`placement_cap`]).
fn upscaler_on() -> bool {
    takes_room(crate::rr::ready(), crate::dlssfg::generated_each(), crate::nr::holds())
}

fn takes_room(rr: bool, generated: u32, nr: bool) -> bool {
    rr || generated > 0 || nr
}

fn placement_room() -> u64 {
    let mut look = LOOK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    refresh_look(&mut look);
    look.figures.map_or(0, |f| placement_room_since(f, look.placed, upscaler_on()))
}

/// Whether the host copies of the title's alias pool share memory as the
/// title's resources share pages (`crate::poolheap`): on a card whose
/// budget is under [`ALIAS_SHARE_UNDER`]. Sharing saves memory and nothing else,
/// so a card with room keeps a host copy of its own for each resource.
/// `LARP_ALIAS_SHARE=1` or `0` says it for the run, whatever the card.
pub(crate) fn share_pool() -> bool {
    static ASKED: std::sync::LazyLock<Option<bool>> =
        std::sync::LazyLock::new(|| match std::env::var("LARP_ALIAS_SHARE").as_deref() {
            Ok("1") => Some(true),
            Ok("0") => Some(false),
            _ => None,
        });
    // By the first figures there are, and then for the run: the budget
    // moves while the title runs, and a pool laid out is not taken apart.
    static BY_BUDGET: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    ASKED.unwrap_or_else(|| match BY_BUDGET.get() {
        Some(&share) => share,
        None => figures().is_some_and(|f| *BY_BUDGET.get_or_init(|| f.budget < ALIAS_SHARE_UNDER)),
    })
}

/// A card whose budget is under 10 GiB, by the first figures there are and then for the run (none yet: no).
pub fn small_card() -> bool {
    static SMALL: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    SMALL.get().copied().unwrap_or_else(|| figures().is_some_and(|f| *SMALL.get_or_init(|| f.budget < 10 << 30)))
}

/// Whether the small host copies are packed into heaps they share
/// (`crate::copyheaps`): on an AMD card whose budget is under
/// [`ALIAS_SHARE_UNDER`] ([`packs_on`]), where a committed buffer of 64 KiB
/// takes 256 KiB. Packing saves memory and nothing else, so other cards make
/// each copy committed. `LARP_PACK_COPIES=1` or `0` says it for the run,
/// whatever the card. (From the jaxe fork, GPL-3.0-or-later.)
pub(crate) fn pack_copies() -> bool {
    static ASKED: std::sync::LazyLock<Option<bool>> =
        std::sync::LazyLock::new(|| match std::env::var("LARP_PACK_COPIES").as_deref() {
            Ok("1") => Some(true),
            Ok("0") => Some(false),
            _ => None,
        });
    static BY_CARD: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    ASKED.unwrap_or_else(|| match BY_CARD.get() {
        Some(&pack) => pack,
        None => figures().is_some_and(|f| {
            *BY_CARD.get_or_init(|| packs_on(crate::host::host().is_some_and(|h| h.is_amd()), f.budget))
        }),
    })
}

/// [`pack_copies`]' rule by the card: an AMD card's, with a budget under
/// [`ALIAS_SHARE_UNDER`].
fn packs_on(amd: bool, budget: u64) -> bool {
    amd && budget < ALIAS_SHARE_UNDER
}

/// Whether the card's budget is under [`SHARE_UNDER`] (e.g. 8 GB GPUs),
/// independent of `LARP_ALIAS_SHARE`: used to pick smaller streamed-texture
/// pool blocks to curb heap slack and WDDM paging near the VRAM budget.
pub(crate) fn tight_budget() -> bool {
    static TIGHT: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    match TIGHT.get() {
        Some(&tight) => tight,
        None => figures().is_some_and(|f| *TIGHT.get_or_init(|| f.budget < SHARE_UNDER)),
    }
}

/// The budget under which the alias pool's host copies share memory
/// ([`share_pool`]): as a Series S, with a host copy each, the layer held
/// 9.4 to 9.7 GB on the card. (The system's budget is under the card's
/// size: a card of 10 GB has about 9.)
const SHARE_UNDER: u64 = 10 << 30;

/// The budget under which the alias pool's host copies share memory
/// ([`share_pool`]): cards up to 16 GB. On an RX 9070 XT sharing held 650 MB
/// less on the card and 760 MB less in RAM at the same frame rate (37.6 ->
/// 38.4 fps, no fault), as measured by the jaxe fork (GPL-3.0-or-later).
/// [`SHARE_UNDER`] still decides the tight-budget choices.
const ALIAS_SHARE_UNDER: u64 = 17 << 30;

// What was given up and what went past the target, since the last line.
const LOOKS: usize = 0;
const LOOKS_OVER: usize = 1;
/// Kept textures dropped for the target, and their bytes.
pub(crate) const KEPT_DROPPED: usize = 2;
pub(crate) const KEPT_DROPPED_BYTES: usize = 3;
/// Textures placed in a heap made past the target (no room in the heaps
/// there were), and textures larger than a heap, given one of their own.
pub(crate) const PAST_TARGET: usize = 4;
pub(crate) const OWN_HEAP: usize = 5;
/// Streamed textures placed; those of them placed on 4 KiB, and the bytes
/// that took less than the default alignment would have
/// (`crate::texheap`).
pub(crate) const PLACED: usize = 6;
pub(crate) const PLACED_SMALL: usize = 7;
pub(crate) const PLACED_SMALL_SAVED: usize = 8;
const COUNTS: usize = 9;

static COUNT: [AtomicU64; COUNTS] = [const { AtomicU64::new(0) }; COUNTS];

/// Counts `n` of `what` (one of the constants above).
pub(crate) fn add(what: usize, n: u64) {
    COUNT[what].fetch_add(n, Relaxed);
}

/// The budget's part of the account's line (`crate::hostmem` `line`), with
/// `kept` bytes of kept textures and the account `a`; the counts are since
/// the last call.
pub(crate) fn line(a: &crate::hostmem::Account, kept: u64) -> String {
    let c: [u64; COUNTS] = std::array::from_fn(|i| COUNT[i].swap(0, Relaxed));
    let mb = |b: u64| b >> 20;
    let Some(f) = figures() else {
        return "; the card's budget: the system reports no figures, so nothing is bounded".to_owned();
    };
    let mut by = [0u64; CLASSES.len()];
    for (pool, bytes) in a.largest(crate::hostmem::Place::Card) {
        by[class(pool) as usize] += bytes;
    }
    // The kept textures are the streamed pool's cache; the heaps' free
    // space is nobody's.
    let kept = kept.min(by[Class::TitleDemand as usize]);
    by[Class::TitleDemand as usize] -= kept;
    by[Class::Cache as usize] += kept + a.free[crate::hostmem::Place::Card as usize];
    let named: u64 = by.iter().sum();
    by[Class::Required as usize] += f.used.saturating_sub(named);
    let classes = CLASSES.iter().map(|&(class, name)| format!("{name} {}", mb(by[class as usize]))).collect::<Vec<_>>().join(", ");
    let heaps = crate::texheap::blocks().map_or(String::new(), |[blocks, pooled, all]| {
        let taken = crate::texheap::bytes().map_or(0, |[_, taken]| taken.saturating_sub(all.saturating_sub(pooled)));
        let [moved, moved_bytes, dropped, no_room] = crate::mips::compacted();
        format!(
            "; the streamed textures' heaps: {blocks} blocks ({} MB pooled, {} MB of them taken), {} MB in heaps of one \
             texture; compacted since the start: {moved} textures moved ({} MB), {dropped} kept ones dropped from \
             sparse heaps, {no_room} moves with no room",
            mb(pooled),
            mb(taken),
            mb(all.saturating_sub(pooled)),
            mb(moved_bytes)
        )
    });
    format!(
        "; the card's budget: target {} of a budget of {}{}, the use {} it by {}; by class: {classes} (what no pool names \
         is with the required){heaps}; since the last line: {} of {} looks over the target, {} kept textures dropped for \
         it ({} MB), {} textures placed in a heap made past it, {} given a heap of their own; of {} streamed textures \
         placed {} on 4 KiB, {} MB less than at 64 KiB",
        mb(f.target()),
        mb(f.budget),
        if f.budget < f.system { " (--card-budget)" } else { "" },
        if f.used > f.target() { "over" } else { "under" },
        mb(f.used.abs_diff(f.target())),
        c[LOOKS_OVER],
        c[LOOKS],
        c[KEPT_DROPPED],
        mb(c[KEPT_DROPPED_BYTES]),
        c[PAST_TARGET],
        c[OWN_HEAP],
        c[PLACED],
        c[PLACED_SMALL],
        mb(c[PLACED_SMALL_SAVED]),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1 << 30;
    /// A Series S-like budget: what the system gives an 8 GB card.
    const EIGHT_GB_BUDGET: u64 = 71 * GIB / 10;

    #[test]
    fn texture_growth_counts_copies_admitted_since_the_sample() {
        let f = Figures { budget: 8 * GIB, system: 8 * GIB, used: 6 * GIB };
        let block = 128 << 20;
        let placed = 64 << 20;
        let grown = f.target() - f.used - placed - block;
        assert!(growth_fits(f, placed, grown, block));
        assert!(!growth_fits(f, placed + 1, grown, block));
        assert!(!growth_fits(f, placed, grown + 1, block));
        assert!(growth_fits(f, 0, grown + 1, block));
        assert!(!growth_fits(f, u64::MAX, grown, block));
    }

    #[test]
    fn neural_rendering_takes_room_as_frame_generation_does() {
        assert!(!takes_room(false, 0, false));
        assert!(takes_room(false, 0, true));
        assert!(takes_room(false, 1, false));
        assert!(takes_room(true, 0, false));
    }

    #[test]
    fn an_eight_gb_card_keeps_room_for_the_upscaler_and_frame_generation() {
        let plain = placement_cap(EIGHT_GB_BUDGET, false);
        let upscaled = placement_cap(EIGHT_GB_BUDGET, true);
        assert_eq!(plain, EIGHT_GB_BUDGET / 10 * 8, "with neither on, as before");
        assert_eq!(plain - upscaled, UPSCALER_ROOM);
        let f = Figures { budget: EIGHT_GB_BUDGET, system: EIGHT_GB_BUDGET, used: 4 * GIB };
        assert_eq!(placement_room_since(f, 0, true), upscaled - 4 * GIB);
        assert_eq!(placement_room_since(f, 0, false), plain - 4 * GIB);
        // A placement that fits under four fifths but eats the upscaler's room is refused.
        let f = Figures { used: upscaled, ..f };
        assert_eq!(placement_room_since(f, 0, true), 0);
        assert!(placement_room_since(f, 0, false) >= UPSCALER_ROOM);
    }

    #[test]
    fn cards_with_room_place_as_before_with_the_upscaler_on() {
        for budget in [SHARE_UNDER, 15 * GIB, 16 * GIB, 22 * GIB, 24 * GIB] {
            assert_eq!(placement_cap(budget, true), budget / 10 * 8, "budget {} MB", budget >> 20);
            assert_eq!(placement_cap(budget, false), budget / 10 * 8);
        }
    }

    #[test]
    fn copies_are_packed_on_amd_cards_up_to_16_gb() {
        assert!(packs_on(true, 8 * GIB));
        assert!(packs_on(true, 15 * GIB));
        assert!(!packs_on(true, 24 * GIB));
        assert!(!packs_on(false, 8 * GIB));
    }

    #[test]
    fn the_target_is_unchanged_by_the_upscaler_room() {
        // (LarpCity PR #5691: the margin is a thirty-second now.)
        let f = Figures { budget: EIGHT_GB_BUDGET, system: EIGHT_GB_BUDGET, used: 0 };
        assert_eq!(f.target(), EIGHT_GB_BUDGET - EIGHT_GB_BUDGET / 32);
    }

    // LarpCity PR #5691: the streaming pressure.
    const PRESSED: Sample = Sample { refused: 1000, pool_milli: 1000, card_over: false, card_over_budget: false, card_room: false };
    const CALM: Sample = Sample { refused: 0, pool_milli: 700, card_over: false, card_over_budget: false, card_room: false };

    fn run(p: &mut Pressure, s: Sample, frames: u32) -> Vec<u32> {
        (0..frames).filter_map(|_| p.step(s)).collect()
    }

    #[test]
    fn far_bands_are_thinned_first_and_the_nearest_last() {
        for level in 0..=MOST_PRESSURE {
            for band in 0..3 {
                assert!(adaptive_drop(level, band) >= adaptive_drop(level, band + 1), "level {level} band {band}");
            }
            if level < MOST_PRESSURE {
                for band in 0..=3 {
                    assert!(adaptive_drop(level, band) <= adaptive_drop(level + 1, band));
                }
            }
        }
        assert_eq!((0..=3).map(|b| adaptive_drop(0, b)).collect::<Vec<_>>(), [0, 0, 0, 0]);
        assert_eq!((0..=3).map(|b| adaptive_drop(1, b)).collect::<Vec<_>>(), [1, 1, 0, 0]);
        assert_eq!((0..=3).map(|b| adaptive_drop(MOST_PRESSURE, b)).collect::<Vec<_>>(), [2, 2, 2, 2]);
    }

    #[test]
    fn thinning_off_never_starts_and_sharp_spares_the_nearest_and_waits_for_the_budget() {
        const OVER_TARGET: Sample = Sample { refused: 0, pool_milli: 500, card_over: true, card_over_budget: false, card_room: false };
        const OVER_BUDGET: Sample = Sample { refused: 0, pool_milli: 500, card_over: true, card_over_budget: true, card_room: false };
        let run = |p: &mut Pressure, s: Sample, mode, frames: u32| (0..frames).filter_map(|_| p.step_as(s, mode)).collect::<Vec<_>>();
        for s in [OVER_TARGET, OVER_BUDGET, PRESSED, CALM] {
            let mut p = Pressure::default();
            // A paging stall asks for a level at once: not here.
            p.paging_stalled();
            assert!(run(&mut p, s, Thinning::Off, 10_000).is_empty());
            assert_eq!(p.level, 0);
        }
        let mut p = Pressure::default();
        assert!(run(&mut p, OVER_TARGET, Thinning::Sharp, 10_000).is_empty(), "nearly full is not full");
        assert_eq!(run(&mut p, OVER_BUDGET, Thinning::Sharp, 10_000), [1, 2]);
        assert_eq!(adaptive_drop(p.level, 3), 0, "the nearest stay whole");
        // Back under the budget the detail comes back.
        assert_eq!(run(&mut p, OVER_TARGET, Thinning::Sharp, LOWER_FRAMES * 20), [1, 0]);
        let mut p = Pressure::default();
        assert_eq!(run(&mut p, PRESSED, Thinning::Sharp, 10_000), [1, 2]);
        for (text, mode) in [("", Some(Thinning::Auto)), ("auto", Some(Thinning::Auto)), (" Sharp ", Some(Thinning::Sharp)), ("OFF", Some(Thinning::Off)), ("0", Some(Thinning::Off)), ("maybe", None)] {
            assert_eq!(Thinning::parse(text), mode, "{text}");
        }
    }

    #[test]
    fn a_card_with_room_is_never_thinned() {
        let mut p = Pressure::default();
        assert!(run(&mut p, CALM, 10_000).is_empty());
        assert!(run(&mut p, Sample { refused: 0, pool_milli: 950, card_over: false, card_over_budget: false, card_room: false }, 10_000).is_empty());
        assert_eq!(p.level, 0);
    }

    #[test]
    fn a_full_pool_gives_detail_back_once_the_card_has_room() {
        // The pool nearly full, nothing refused.
        let full = Sample { refused: 0, pool_milli: 931, card_over: false, card_over_budget: false, card_room: false };
        let mut p = Pressure::default();
        run(&mut p, PRESSED, RAISE_FRAMES * MOST_PRESSURE);
        assert!(run(&mut p, full, 70_000).is_empty());
        let levels = run(&mut p, Sample { card_room: true, ..full }, LOWER_FRAMES * 4);
        assert_eq!(levels, [3, 2, 1, 0]);
        // Refused again it thins as before, room or not.
        assert_eq!(run(&mut p, Sample { card_room: true, ..PRESSED }, RAISE_FRAMES), [1]);
    }

    #[test]
    fn detail_comes_back_soon_where_the_card_has_room_whatever_came_before() {
        let mut p = Pressure { level: 4, bounces: MOST_BOUNCES, ..Pressure::default() };
        let room = Sample { refused: 0, pool_milli: 640, card_over: false, card_over_budget: false, card_room: true };
        assert_eq!(run(&mut p, room, LOWER_FRAMES_ROOM * 4), [3, 2, 1, 0]);
        // Without that room it waits as long as before.
        let mut p = Pressure { level: 4, bounces: MOST_BOUNCES, ..Pressure::default() };
        assert!(run(&mut p, Sample { card_room: false, ..room }, (LOWER_FRAMES << MOST_BOUNCES) - 1).is_empty());
    }

    #[test]
    fn what_a_repair_put_past_the_target_goes_as_the_use_does() {
        const MB: u64 = 1 << 20;
        let target = 6531 * MB;
        // 400 MB brought back, the use 300 past the target: those 300 count, and no more.
        assert_eq!(still_brought(400 * MB, 6831 * MB, target), 300 * MB);
        // More use than the repair's own doing is a card too full.
        assert_eq!(still_brought(300 * MB, 7031 * MB, target), 300 * MB);
        assert_eq!(still_brought(300 * MB, 6500 * MB, target), 0);
    }

    #[test]
    fn refusals_raise_fast_and_calm_lowers_slowly() {
        let mut p = Pressure::default();
        assert_eq!(run(&mut p, PRESSED, RAISE_FRAMES * MOST_PRESSURE), [1, 2, 3, 4]);
        // Held at the most.
        assert!(run(&mut p, PRESSED, 1000).is_empty());
        // A full pool that takes what it asks for holds the level.
        assert!(run(&mut p, Sample { refused: 0, pool_milli: 990, card_over: false, card_over_budget: false, card_room: false }, 10_000).is_empty());
        assert_eq!(run(&mut p, CALM, LOWER_FRAMES - 1), Vec::<u32>::new());
        assert_eq!(run(&mut p, CALM, 1), [3]);
        // The card past its target presses as refusals do.
        let mut q = Pressure::default();
        assert_eq!(run(&mut q, Sample { refused: 0, pool_milli: 500, card_over: true, card_over_budget: false, card_room: false }, RAISE_FRAMES), [1]);
    }

    #[test]
    fn a_paging_stall_sheds_only_with_the_switch_on_and_the_card_at_its_target() {
        let card = |used: u64| Some(Figures { budget: 8 << 30, system: 8 << 30, used });
        let target = card(0).unwrap().target();
        assert!(sheds_for_stall(true, true, card(target)));
        assert!(sheds_for_stall(true, true, card(8 << 30)));
        assert!(!sheds_for_stall(true, true, card(target - 1)), "a card with room");
        assert!(!sheds_for_stall(true, false, card(8 << 30)), "LARP_PAGING_SHED=0");
        assert!(!sheds_for_stall(false, true, card(8 << 30)), "no new stall");
        assert!(!sheds_for_stall(true, true, None), "no figures");
    }

    #[test]
    fn a_paging_stall_raises_the_pressure_at_once() {
        // As `pressure_tick` steps it: a stall counts as over the budget.
        const STALLED: Sample = Sample { refused: 0, pool_milli: 500, card_over: true, card_over_budget: true, card_room: false };
        let mut p = Pressure::default();
        p.paging_stalled();
        assert_eq!(run(&mut p, STALLED, 1), [1], "the first frame after the stall, not the eighth");
        // Each later stall raises again at once, up to the most.
        for level in 2..=MOST_PRESSURE {
            p.paging_stalled();
            assert_eq!(run(&mut p, STALLED, 1), [level]);
        }
        p.paging_stalled();
        assert!(run(&mut p, STALLED, 1).is_empty(), "held at the most");
    }

    #[test]
    fn a_small_cards_target_leaves_a_thirty_second_of_its_budget() {
        let f = |budget: u64| Figures { budget, system: budget, used: 0 };
        // A 6 GB laptop's budget: 5226 MB, the target 163 MB under it.
        assert_eq!(f(5226 << 20).target() >> 20, 5226 - 5226 / 32 - 1);
        // A small budget keeps the least margin.
        assert_eq!(f(4096 << 20).target(), (4096 - 160) << 20);
        // A large one a thirty-second.
        assert_eq!(f(16 << 30).target(), (16 << 30) - (512 << 20));
    }

    #[test]
    fn the_card_past_its_target_thins_far_bands_only_and_holds() {
        const OVER: Sample = Sample { refused: 0, pool_milli: 500, card_over: true, card_over_budget: false, card_room: false };
        let mut p = Pressure::default();
        // Raised to the card's most and held there, however long.
        assert_eq!(run(&mut p, OVER, 100_000), (1..=CARD_OVER_MOST).collect::<Vec<_>>());
        // Refusals raise past it; the card past its target alone then
        // lowers back to its most, not below.
        let hot = Sample { refused: 5, pool_milli: 1000, card_over: true, card_over_budget: false, card_room: false };
        assert_eq!(run(&mut p, hot, RAISE_FRAMES * 2), [3, 4]);
        let levels = run(&mut p, OVER, 1_000_000);
        assert_eq!(levels.last(), Some(&CARD_OVER_MOST));
        assert!(levels.iter().all(|&l| l >= CARD_OVER_MOST));
    }

    #[test]
    fn the_card_past_its_os_budget_steps_to_max_pressure_and_recovers() {
        const OVER_BUDGET: Sample = Sample { refused: 0, pool_milli: 500, card_over: true, card_over_budget: true, card_room: false };
        const OVER_TARGET: Sample = Sample { refused: 0, pool_milli: 500, card_over: true, card_over_budget: false, card_room: false };
        let mut p = Pressure::default();
        assert_eq!(run(&mut p, OVER_BUDGET, RAISE_FRAMES * MOST_PRESSURE), [1, 2, 3, 4]);
        assert!(run(&mut p, OVER_BUDGET, 10_000).is_empty());
        // Dropping back under the OS budget (still over target) relaxes to CARD_OVER_MOST.
        let levels = run(&mut p, OVER_TARGET, 1_000_000);
        assert_eq!(levels.last(), Some(&CARD_OVER_MOST));
        // Dropping under target relaxes all the way to 0.
        let levels = run(&mut p, CALM, 1_000_000);
        assert_eq!(levels.last(), Some(&0));
    }

    #[test]
    fn a_lowering_undone_soon_after_asks_for_a_longer_calm() {
        let mut p = Pressure::default();
        run(&mut p, PRESSED, RAISE_FRAMES * 2);
        assert_eq!(p.level, 2);
        assert_eq!(run(&mut p, CALM, LOWER_FRAMES), [1]);
        // Pressed again at once: a bounce.
        assert_eq!(run(&mut p, PRESSED, RAISE_FRAMES), [2]);
        assert_eq!(p.bounces, 1);
        assert!(run(&mut p, CALM, LOWER_FRAMES * 2 - 1).is_empty());
        assert_eq!(run(&mut p, CALM, 1), [1]);
        // Bounces are bounded.
        for _ in 0..10 {
            run(&mut p, PRESSED, RAISE_FRAMES);
            run(&mut p, CALM, LOWER_FRAMES << MOST_BOUNCES);
        }
        assert!(p.bounces <= MOST_BOUNCES);
    }
}
