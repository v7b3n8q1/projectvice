//! Host-side panels blended over the completed back buffer, including frame
//! generation presents. While hidden, the present only reads one flag.
//! F9 and F10 share a drawing worker. The small notices fit around the
//! panels actually drawn on this frame.

pub mod advisor;
mod blend;
mod copy;
mod fit;
pub mod perf;
mod places;

pub use perf::settings_stats;
pub use places::{SettingsTransform, hide, settings_point, settings_point_is_current, settings_transform, show_settings};
pub(crate) use copy::{PreparedPanels, prepare_panels as prepare, record};
pub use places::{hide_award, show_award};
pub(crate) use places::{hide_alert, hide_corner, hide_top, menu_shown, show_notice, show_perf, show_progress, shown, top_shown};

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};

/// The version of the running `vodka.exe`, for the panels. Set once at start.
static VERSION: OnceLock<String> = OnceLock::new();

pub fn set_version(version: &str) {
    let _ = VERSION.set(version.to_owned());
}

pub fn version() -> &'static str {
    VERSION.get().map_or("", String::as_str)
}

static PANEL_PERCENT: AtomicU32 = AtomicU32::new(100);

/// Resize the F9 panel on its next drawing, within 70% to 200%.
pub fn ask_panel_scale(percent: u32) {
    PANEL_PERCENT.store(percent.clamp(70, 200), Ordering::Relaxed);
}

/// The requested F9 size before fitting the panel to the output.
pub fn panel_scale() -> u32 {
    PANEL_PERCENT.load(Ordering::Relaxed)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PanelPosition {
    #[default]
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    /// Anywhere: the share of the free room left of it and above it, in percent.
    Custom(u32, u32),
}

impl PanelPosition {
    pub fn from_index(index: u32) -> Self {
        match index {
            1 => Self::TopRight,
            2 => Self::BottomLeft,
            3 => Self::BottomRight,
            4 => Self::Custom(PANEL_X.load(Ordering::Relaxed), PANEL_Y.load(Ordering::Relaxed)),
            _ => Self::TopLeft,
        }
    }
}

static POSITION: AtomicU32 = AtomicU32::new(0);
static PANEL_X: AtomicU32 = AtomicU32::new(0);
static PANEL_Y: AtomicU32 = AtomicU32::new(0);
static CLASSIC: AtomicU32 = AtomicU32::new(0);
static MENU_PERCENT: AtomicU32 = AtomicU32::new(100);
static OPACITY: AtomicU32 = AtomicU32::new(80);

pub fn ask_panel_position(position: PanelPosition) {
    let index = match position {
        PanelPosition::TopLeft => 0,
        PanelPosition::TopRight => 1,
        PanelPosition::BottomLeft => 2,
        PanelPosition::BottomRight => 3,
        PanelPosition::Custom(x, y) => {
            ask_panel_x(x);
            ask_panel_y(y);
            4
        }
    };
    POSITION.store(index, Ordering::Relaxed);
}

/// [`PanelPosition::Custom`]'s place, in percent.
pub fn ask_panel_x(percent: u32) {
    PANEL_X.store(percent.min(100), Ordering::Relaxed);
}

pub fn ask_panel_y(percent: u32) {
    PANEL_Y.store(percent.min(100), Ordering::Relaxed);
}

/// `panel_style`: the F9 panel of 0.1.0, or the new one.
pub fn ask_classic_panel(on: bool) {
    CLASSIC.store(u32::from(on), Ordering::Relaxed);
}

pub fn classic_panel() -> bool {
    CLASSIC.load(Ordering::Relaxed) != 0
}

pub fn panel_position() -> PanelPosition {
    PanelPosition::from_index(POSITION.load(Ordering::Relaxed))
}

pub fn ask_menu_scale(percent: u32) {
    MENU_PERCENT.store(percent.clamp(75, 115), Ordering::Relaxed);
}

pub fn menu_scale() -> u32 {
    MENU_PERCENT.load(Ordering::Relaxed)
}

pub fn ask_overlay_opacity(percent: u32) {
    OPACITY.store(percent.clamp(40, 100), Ordering::Relaxed);
}

pub fn overlay_opacity() -> u32 {
    OPACITY.load(Ordering::Relaxed)
}
