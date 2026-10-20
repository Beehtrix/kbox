//! klab theme: a GPUI Kit theme file (`assets/themes/klab-dark.json`) plus the embedded font.

pub mod fonts;

use std::{rc::Rc, time::Duration};

use gpui_kit::component::{ActiveTheme as _, Theme, ThemeSet};
use gpui_kit::{App, FontFeatures, Styled, px};

/// The default dark theme in GPUI Kit's theme format, embedded in the binary.
pub const DEFAULT_DARK_JSON: &str = include_str!("../../assets/themes/klab-dark.json");

/// Height of a code line (§2.5).
pub const CODE_LINE_HEIGHT: f32 = 19.4;

/// Installs the embedded fonts and the klab theme (dark mode, flat, no focus ring, no motion).
/// Call right after `gpui_kit::init`.
pub fn init(cx: &mut App) {
    let set: ThemeSet = serde_json::from_str(DEFAULT_DARK_JSON).expect("klab-dark.json is valid");
    let config = Rc::new(
        set.themes
            .into_iter()
            .next()
            .expect("klab-dark.json has a theme"),
    );
    let family = config.mono_font_family.clone().unwrap_or_default();
    let family = fonts::register_and_resolve(&family, cx);

    Theme::update(cx, |theme| {
        theme.apply_config(&config);
        theme.font_family = family.clone().into();
        theme.mono_font_family = family.into();
        theme.focus_ring = false;
        let motion = &mut theme.motion;
        motion.duration_instant = Duration::ZERO;
        motion.duration_fast = Duration::ZERO;
        motion.duration_normal = Duration::ZERO;
        motion.duration_slow = Duration::ZERO;
    });
}

/// Code text (§3, §2.5): the theme's mono font, fixed line height, no ligatures.
pub fn code_text<E: Styled>(element: E, cx: &App) -> E {
    let theme = cx.theme();
    element
        .font_family(theme.mono_font_family.clone())
        .text_size(theme.mono_font_size)
        .line_height(px(CODE_LINE_HEIGHT))
        .font_features(FontFeatures::disable_ligatures())
}

#[cfg(test)]
mod tests {
    use gpui_kit::component::ThemeMode;

    use super::*;

    #[test]
    fn default_theme_applies() {
        let set: ThemeSet = serde_json::from_str(DEFAULT_DARK_JSON).unwrap();
        let config = Rc::new(set.themes.into_iter().next().unwrap());
        let mut theme = Theme::default();
        theme.apply_config(&config);
        assert_eq!(theme.mode, ThemeMode::Dark);
        assert_eq!(theme.radius, px(0.));
        assert_eq!(theme.mono_font_size, px(12.5));
        assert_eq!(theme.colors.background, gpui_kit::rgb(0x1b1d23).into());
        assert_eq!(theme.colors.primary, gpui_kit::rgb(0xa58bff).into());
        assert!(theme.highlight_theme.style("keyword").is_some());
    }
}
