//! The overlays' own looks, set from F10 and the file but held by the layer
//! alone (`larp_gpu::overlay`): the F9 panel's corner, the F10 menu's size
//! and the overlays' opacity. They share `panel_scale`'s target, live and
//! outside the title's block, and the key tells which one is meant.

use super::{Setting, Target, When, layer_default};
use larp_game::settings::{Choice, Page};
use larp_gpu::overlay::{self, PanelPosition};

macro_rules! percentages {
    ($($n:literal),+) => {
        &[$(Choice { text: concat!(stringify!($n), "%"), value: $n as f64 / 100.0 }),+]
    };
}

pub(super) const EXTRA: &[Setting] = &[
    Setting {
        key: "panel_position",
        page: Page::Picture,
        label: "Performance overlay position",
        about: "Choose where on the screen F9 stands.",
        target: Target::PanelScale,
        choices: &[
            Choice { text: "top-left", value: 0.0 },
            Choice { text: "top-right", value: 1.0 },
            Choice { text: "bottom-left", value: 2.0 },
            Choice { text: "bottom-right", value: 3.0 },
            Choice { text: "custom", value: 4.0 },
        ],
        when: When::Now,
        env: Some("LARP_PANEL_POSITION"),
    },
    Setting {
        key: "panel_style",
        page: Page::Picture,
        label: "Performance overlay style",
        about: "New: three even figures and the frame times. Classic: the overlay of ProjectVice 0.1.0.",
        target: Target::PanelScale,
        choices: &[
            Choice { text: "new", value: 0.0 },
            Choice { text: "classic", value: 1.0 },
        ],
        when: When::Now,
        env: Some("LARP_PANEL_STYLE"),
    },
    Setting {
        key: "panel_x",
        page: Page::Picture,
        label: "Performance overlay, left to right",
        about: "Where F9 stands when its position is Custom.",
        target: Target::PanelScale,
        choices: percentages!(
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17,
            18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35,
            36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53,
            54, 55, 56, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70, 71,
            72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86, 87, 88, 89,
            90, 91, 92, 93, 94, 95, 96, 97, 98, 99, 100
        ),
        when: When::Now,
        env: Some("LARP_PANEL_X"),
    },
    Setting {
        key: "panel_y",
        page: Page::Picture,
        label: "Performance overlay, top to bottom",
        about: "Where F9 stands when its position is Custom.",
        target: Target::PanelScale,
        choices: percentages!(
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17,
            18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35,
            36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53,
            54, 55, 56, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70, 71,
            72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86, 87, 88, 89,
            90, 91, 92, 93, 94, 95, 96, 97, 98, 99, 100
        ),
        when: When::Now,
        env: Some("LARP_PANEL_Y"),
    },
    Setting {
        key: "menu_scale",
        page: Page::Picture,
        label: "Settings menu size",
        about: "Resize the F10 menu and its text. The menu stays centered.",
        target: Target::PanelScale,
        choices: percentages!(75, 80, 85, 90, 95, 100, 105, 110, 115),
        when: When::Now,
        env: Some("LARP_MENU_SCALE"),
    },
    Setting {
        key: "overlay_opacity",
        page: Page::Picture,
        label: "Overlay opacity",
        about: "Lower values show more of the game behind F9, F10 and notices. Text stays solid.",
        target: Target::PanelScale,
        choices: percentages!(40, 45, 50, 55, 60, 65, 70, 75, 80, 85, 90, 95, 100),
        when: When::Now,
        env: Some("LARP_OVERLAY_OPACITY"),
    },
    Setting {
        key: "achievement_sound",
        page: Page::Picture,
        label: "Achievement sound",
        about: "What plays when you unlock an achievement.",
        target: Target::PanelScale,
        choices: &[
            Choice { text: "off", value: 0.0 },
            Choice { text: "1", value: 1.0 },
            Choice { text: "2", value: 2.0 },
            Choice { text: "3", value: 3.0 },
        ],
        when: When::Now,
        env: Some("LARP_ACHIEVEMENT_SOUND"),
    },
    Setting {
        key: "achievement_volume",
        page: Page::Picture,
        label: "Achievement volume",
        about: "How loud that sound is.",
        target: Target::PanelScale,
        choices: percentages!(10, 20, 30, 40, 50, 60, 70, 80, 90, 100),
        when: When::Now,
        env: Some("LARP_ACHIEVEMENT_VOLUME"),
    },
];

/// A percentage from `min` to `max` in a variable: `85`, `85%` or `0.85`.
pub(super) fn parse_percent_env(text: &str, min: u32, max: u32) -> Option<f64> {
    let t = text.trim();
    let percent = match t.strip_suffix('%') {
        Some(n) => n.trim().parse::<f64>().ok()?,
        None => {
            let n = t.parse::<f64>().ok()?;
            if n <= 10.0 { n * 100.0 } else { n }
        }
    };
    let percent = percent.round();
    (percent.is_finite() && (f64::from(min)..=f64::from(max)).contains(&percent)).then_some(percent / 100.0)
}

pub(super) fn apply(def: &Setting, value: Option<f64>) {
    let value = value.or_else(|| {
        def.choices.iter().find(|c| Some(c.text) == layer_default(def)).map(|c| c.value)
    });
    let Some(value) = value else { return };
    let percent = (value * 100.0).round() as u32;
    match def.key {
        "panel_position" => overlay::ask_panel_position(PanelPosition::from_index(value as u32)),
        "panel_x" => overlay::ask_panel_x(percent),
        "panel_y" => overlay::ask_panel_y(percent),
        "achievement_sound" => crate::achievements::ask_sound(value as u32),
        "achievement_volume" => crate::achievements::ask_volume(percent),
        "panel_style" => overlay::ask_classic_panel(value != 0.0),
        "overlay_opacity" => overlay::ask_overlay_opacity(percent),
        "menu_scale" => overlay::ask_menu_scale(percent),
        "panel_scale" => overlay::ask_panel_scale(percent),
        _ => tracing::warn!(key = def.key, "settings: not one of the overlays' looks"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::parse;

    #[test]
    fn percentage_ranges_and_all_file_choices_are_unambiguous() {
        for def in EXTRA {
            assert_eq!(parse(def, "default"), Some(None));
            assert_eq!(parse(def, "unknown"), None);
            assert!(def.choices.iter().any(|c| Some(c.text) == layer_default(def)));
            for (i, choice) in def.choices.iter().enumerate() {
                assert_eq!(parse(def, choice.text), Some(Some(i)));
            }
            if matches!(def.key, "panel_position" | "panel_style" | "panel_x" | "panel_y" | "achievement_sound" | "achievement_volume") {
                assert_eq!(parse(def, "middle"), None);
                continue;
            }
            let (lo, hi) = if def.key == "menu_scale" { (75, 115) } else { (40, 100) };
            for n in lo..=hi {
                let factor = f64::from(n) / 100.0;
                for text in [format!("{n}"), format!("{n}%"), factor.to_string()] {
                    assert_eq!(parse_percent_env(&text, lo, hi), Some(factor));
                }
                assert_eq!(parse(def, &format!("{n}%")).is_some(), n % 5 == 0);
            }
            for text in [format!("{}%", lo - 1), format!("{}", hi + 1), "NaN".into(), "inf".into()] {
                assert_eq!(parse_percent_env(&text, lo, hi), None);
            }
        }
    }
}
