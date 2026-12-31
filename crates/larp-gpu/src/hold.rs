//! `LARP_HOLD_RATE`: the rate held in heavy places by drawing less of what is far away.
//!
//! In the title's city a frame of an RX 6600 takes some 32 ms and 1.1 ms more for every
//! thousand draws (a play of 80 minutes, 2026-12-29): at 9,000 draws the rate is 23 to 24. The
//! draw distance can be changed while the title runs, without a stop (`larp_hle::settings`), so
//! while frames take longer than the rate asked for allows, it is brought down in steps, and
//! from the second step on fewer people and cars are let in. The generated frames are left as the player has them. When it gets light again all of it comes
//! back, step by step.
//!
//! No measure of the card is needed: a rate that is held under its cap says nothing of what
//! is left, so a step back is tried, and undone if frames get slow again; each such failure
//! doubles the wait before the next try. Where the steps gain nothing (the time goes elsewhere:
//! a full card, the processor) everything is given back and left alone for a while.
//!
//! `LARP_HOLD_RATE`: a rate from 20 to 60 (`1`: 30); unset or `0`: off. Never above the title's
//! own cap. `LARP_HOLD_RENDER=1` (off unless asked for) also lets the render size go down one
//! step where the last step is not enough; the title makes its targets again for that, which
//! can be seen as a short stop, so it is done once a minute at most.

use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

/// What each step leaves of the draw distance, and of the people and cars let in.
const STEPS: [(f32, f32); 5] = [(1.0, 1.0), (0.85, 1.0), (0.72, 0.9), (0.6, 0.8), (0.5, 0.7)];
const LAST: usize = STEPS.len() - 1;
/// What [`Governor::small`] leaves of each side of the picture (Balanced to Performance).
const SMALLER: f32 = 0.862;

/// How long frames are gathered before they are judged, and how many at least.
const WINDOW_US: u64 = 2_000_000;
const WINDOW_FRAMES: usize = 24;
/// A frame longer than this is a stop (loading, a teleport), not a rate.
const STOP_US: u32 = 250_000;
/// Fewer draws than this: a menu, a film, a loading screen.
const WORLD_DRAWS: u64 = 500;
/// Over the time asked for by these parts: slow, much too slow. Under the first: held.
const HELD: f64 = 1.012;
const SLOW: f64 = 1.025;
const MUCH: f64 = 1.25;
/// How long the rate must be held before a step back, at first and at most.
const CALM_US: u64 = 10_000_000;
const CALM_MOST_US: u64 = 160_000_000;
/// Frames slow within this long of a step back: it was too early.
const PROBE_US: u64 = 12_000_000;
/// Slow windows at the last step before what it gained is looked at.
const PATIENCE: u32 = 5;
/// The least gain worth the picture, as a part of the frame.
const GAIN: f64 = 0.03;
/// How long everything is left alone where nothing was gained.
const REST_US: u64 = 90_000_000;
/// The least time between two changes of the render size.
const SIZE_US: u64 = 60_000_000;

/// The decisions, on frame times alone (its clock is their sum).
#[derive(Debug)]
struct Governor {
    target_us: f64,
    /// Whether the render size may go down.
    sizes: bool,
    now: u64,
    frames: Vec<u32>,
    gathered: u64,
    /// The next window is not judged: a step is still being taken up.
    settling: bool,
    step: usize,
    small: bool,
    /// Slow windows one after another.
    slow: u32,
    /// How long the rate has been held.
    calm: u64,
    /// How long it must be before a step back.
    wait: u64,
    /// When the last step back was.
    probed: Option<u64>,
    /// The frame's time when the first step was taken.
    before: f64,
    rest_until: u64,
    sized: Option<u64>,
}

/// What a window led to.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Change {
    step: usize,
    small: bool,
    mean_us: f64,
    why: &'static str,
}

impl Governor {
    fn new(target_us: f64, sizes: bool) -> Self {
        Self {
            target_us,
            sizes,
            now: 0,
            frames: Vec::new(),
            gathered: 0,
            settling: false,
            step: 0,
            small: false,
            slow: 0,
            calm: 0,
            wait: CALM_US,
            probed: None,
            before: 0.0,
            rest_until: 0,
            sized: None,
        }
    }

    fn clear(&mut self) {
        self.frames.clear();
        self.gathered = 0;
    }

    /// One frame of the title's: its time and draws.
    fn frame(&mut self, us: u32, draws: u64) -> Option<Change> {
        self.now += u64::from(us);
        if us > STOP_US || draws < WORLD_DRAWS {
            // What follows a stop is loading: that window is not judged either.
            self.clear();
            self.settling = true;
            self.slow = 0;
            return None;
        }
        self.frames.push(us);
        self.gathered += u64::from(us);
        if self.gathered < WINDOW_US || self.frames.len() < WINDOW_FRAMES {
            return None;
        }
        // The mean without the longest tenth: hitches are not the rate.
        self.frames.sort_unstable();
        let kept = self.frames.len() - self.frames.len() / 10;
        let mean = self.frames[..kept].iter().map(|&us| f64::from(us)).sum::<f64>() / kept as f64;
        let took = self.gathered;
        self.clear();
        if std::mem::take(&mut self.settling) || self.now < self.rest_until {
            return None;
        }
        self.judge(mean, took)
    }

    fn judge(&mut self, mean: f64, took: u64) -> Option<Change> {
        let over = mean / self.target_us;
        if over > SLOW {
            self.calm = 0;
            self.slow += 1;
            return self.slower(mean, over);
        }
        self.slow = 0;
        if over > HELD {
            return None;
        }
        self.calm += took;
        if self.probed.is_some_and(|at| self.now - at > PROBE_US) {
            // The step back held.
            self.probed = None;
            self.wait = (self.wait / 2).max(CALM_US);
        }
        if self.calm < self.wait || (self.step == 0 && !self.small) {
            return None;
        }
        if self.step == 0 {
            // The size last: it costs a stop.
            if self.sized.is_some_and(|at| self.now - at < SIZE_US) {
                return None;
            }
            return self.change(0, false, mean, "light again: the render size back");
        }
        self.probed = Some(self.now);
        self.change(self.step - 1, self.small, mean, "the rate is held: a step back")
    }

    fn slower(&mut self, mean: f64, over: f64) -> Option<Change> {
        if let Some(at) = self.probed.take()
            && self.now - at <= PROBE_US
        {
            self.wait = (self.wait * 2).min(CALM_MOST_US);
            return self.change((self.step + 1).min(LAST), self.small, mean, "too early: the step again");
        }
        // One slow window may be a turn of the view.
        if self.slow < 2 {
            return None;
        }
        if self.step < LAST {
            if self.step == 0 && !self.small {
                self.before = mean;
            }
            let by = if over > MUCH { 2 } else { 1 };
            return self.change((self.step + by).min(LAST), self.small, mean, "frames too slow");
        }
        if self.slow < PATIENCE {
            return None;
        }
        if mean > self.before * (1.0 - GAIN) {
            self.rest_until = self.now + REST_US;
            self.wait = CALM_US;
            return self.change(0, false, mean, "nothing gained: left alone for a while");
        }
        let may = self.sizes && !self.small && self.sized.is_none_or(|at| self.now - at >= SIZE_US);
        if may {
            return self.change(self.step, true, mean, "the last step is not enough: a smaller render size");
        }
        None
    }

    fn change(&mut self, step: usize, small: bool, mean_us: f64, why: &'static str) -> Option<Change> {
        self.slow = 0;
        self.calm = 0;
        if step == self.step && small == self.small {
            return None;
        }
        if small != self.small {
            self.sized = Some(self.now);
        }
        self.step = step;
        self.small = small;
        self.settling = true;
        Some(Change { step, small, mean_us, why })
    }
}

/// The rate `LARP_HOLD_RATE` asks for; `None`: off.
fn asked(value: Option<&str>) -> Option<u32> {
    match value?.trim().to_ascii_lowercase().as_str() {
        "1" | "on" | "true" | "yes" => Some(30),
        text => text.parse().ok().filter(|rate| (20..=60).contains(rate)),
    }
}

fn rate() -> Option<u32> {
    static RATE: OnceLock<Option<u32>> = OnceLock::new();
    *RATE.get_or_init(|| {
        let rate = asked(std::env::var("LARP_HOLD_RATE").ok().as_deref());
        if let Some(rate) = rate {
            tracing::info!(
                rate,
                "hold rate: in heavy places less is drawn of what is far away, until the rate is held (LARP_HOLD_RATE=0: never)"
            );
        }
        rate
    })
}

static GOVERNOR: Mutex<Option<Governor>> = Mutex::new(None);
static STEP: AtomicU32 = AtomicU32::new(0);

/// A frame of the title's was presented, `us` after the one before, with `draws` draws.
pub(crate) fn presented(us: u32, draws: u64) {
    let Some(rate) = rate() else { return };
    let target = (1e6 / f64::from(rate)).max(crate::frame::least_interval_us() as f64);
    let change = {
        let mut governor = GOVERNOR.lock().unwrap_or_else(|e| e.into_inner());
        let governor = governor.get_or_insert_with(|| {
            Governor::new(target, std::env::var("LARP_HOLD_RENDER").is_ok_and(|v| v.trim() == "1"))
        });
        governor.target_us = target;
        governor.frame(us, draws)
    };
    let Some(change) = change else { return };
    STEP.store(change.step as u32, Relaxed);
    crate::dlss::hold_scale(if change.small { SMALLER } else { 1.0 });
    tracing::info!(
        step = change.step,
        draw_distance = format_args!("{:.0}%", STEPS[change.step].0 * 100.0),
        people_and_cars = format_args!("{:.0}%", STEPS[change.step].1 * 100.0),
        smaller_picture = change.small,
        frame_ms = format_args!("{:.1}", change.mean_us / 1e3),
        target_ms = format_args!("{:.1}", target / 1e3),
        draws,
        "hold rate: {}",
        change.why
    );
}

fn step() -> (f32, f32) {
    STEPS[(STEP.load(Relaxed) as usize).min(LAST)]
}

/// What is left of the player's draw distance now (1: all of it).
pub fn draw_distance() -> f32 {
    step().0
}

/// What is left of the player's people and cars now (1: all of them).
pub fn population() -> f32 {
    step().1
}

#[cfg(test)]
mod tests {
    use super::*;

    const T30: f64 = 1e6 / 30.0;

    /// Runs `seconds` of frames whose time the step decides; the changes on the way.
    fn play(g: &mut Governor, seconds: u64, ms: impl Fn(usize, bool) -> f64) -> Vec<Change> {
        let end = g.now + seconds * 1_000_000;
        let mut changes = Vec::new();
        while g.now < end {
            let us = (ms(g.step, g.small) * 1e3).max(T30) as u32;
            changes.extend(g.frame(us, 5000));
        }
        changes
    }

    #[test]
    fn a_light_place_changes_nothing() {
        let mut g = Governor::new(T30, true);
        assert!(play(&mut g, 300, |_, _| 25.0).is_empty());
    }

    #[test]
    fn a_heavy_place_is_brought_to_the_rate_and_no_further() {
        // 42 ms, 3 less a step: held from the third on.
        let mut g = Governor::new(T30, false);
        let changes = play(&mut g, 30, |step, _| 42.0 - 3.0 * step as f64);
        assert_eq!(g.step, 3, "{changes:?}");
        assert!(!g.small);
    }

    #[test]
    fn all_of_it_comes_back_when_it_gets_light() {
        let mut g = Governor::new(T30, false);
        play(&mut g, 30, |step, _| 42.0 - 3.0 * step as f64);
        play(&mut g, 90, |_, _| 24.0);
        assert_eq!(g.step, 0);
    }

    #[test]
    fn a_step_back_that_fails_is_tried_ever_less_often() {
        // The second step holds the rate, the first does not.
        let ms = |step: usize, _: bool| if step >= 2 { 30.0 } else { 38.0 };
        let mut g = Governor::new(T30, false);
        let changes = play(&mut g, 900, ms);
        let tries = changes.iter().filter(|c| c.why.contains("a step back")).count();
        assert!((2..=12).contains(&tries), "{tries} tries in 15 minutes");
        assert_eq!(g.wait, CALM_MOST_US);
    }

    #[test]
    fn where_nothing_is_gained_the_picture_is_given_back() {
        let mut g = Governor::new(T30, true);
        let changes = play(&mut g, 60, |_, _| 45.0);
        assert!(changes.iter().any(|c| c.step == 0 && c.why.contains("nothing gained")), "{changes:?}");
        assert_eq!((g.step, g.small), (0, false));
        assert!(g.rest_until > g.now, "and left alone");
    }

    #[test]
    fn the_render_size_goes_down_only_if_allowed_and_last() {
        let ms = |step: usize, small: bool| 46.0 - 2.0 * step as f64 - if small { 6.0 } else { 0.0 };
        let mut without = Governor::new(T30, false);
        assert!(play(&mut without, 120, ms).iter().all(|c| !c.small));
        assert_eq!(without.step, LAST);
        let mut with = Governor::new(T30, true);
        let changes = play(&mut with, 60, ms);
        let first = changes.iter().find(|c| c.small).expect("a smaller size");
        assert_eq!(first.step, LAST);
        play(&mut with, 400, |_, _| 24.0);
        assert_eq!((with.step, with.small), (0, false), "the size back too");
    }

    #[test]
    fn stops_menus_and_short_stalls_are_no_reason() {
        let mut g = Governor::new(T30, false);
        for _ in 0..100 {
            assert_eq!(g.frame(400_000, 5000), None, "a stop");
        }
        for _ in 0..2000 {
            assert_eq!(g.frame(60_000, 40), None, "a menu");
        }
        play(&mut g, 10, |_, _| 25.0);
        for _ in 0..5 {
            g.frame(70_000, 5000);
        }
        play(&mut g, 10, |_, _| 25.0);
        assert_eq!(g.step, 0);
        // A hitch every second does not count as the rate.
        for n in 0..3000 {
            assert_eq!(g.frame(if n % 30 == 0 { 120_000 } else { 33_333 }, 5000), None);
        }
    }

    #[test]
    fn the_switch_takes_a_rate() {
        assert_eq!(asked(None), None);
        assert_eq!(asked(Some("0")), None);
        assert_eq!(asked(Some("1")), Some(30));
        assert_eq!(asked(Some(" 40 ")), Some(40));
        assert_eq!(asked(Some("5")), None);
        assert_eq!(asked(Some("300")), None);
    }

    #[test]
    fn steps_only_ever_leave_less() {
        assert_eq!(STEPS[0], (1.0, 1.0));
        assert!(STEPS.windows(2).all(|s| s[1].0 < s[0].0 && s[1].1 <= s[0].1));
    }
}
