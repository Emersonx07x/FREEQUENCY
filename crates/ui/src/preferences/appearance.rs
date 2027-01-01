use rufin_core::settings::{AccentPreference, Settings, ThemePreference, app::FreequencyIntensity};

use rufin_core::themes::{Mode, Theme};
use std::{cell::RefCell, path::PathBuf};

pub struct ApplicationAppearance {
    override_provider: gtk::CssProvider,
    dynamic_provider: gtk::CssProvider,
    dynamic_palette: RefCell<Option<([u8;3], [u8;3])>>,
    dynamic_intensity: std::cell::Cell<Option<(FreequencyIntensity, bool)>>,
    pub themes: RefCell<Vec<Theme>>,
    pub errors: RefCell<Vec<String>>,
    pub system_style: adw::StyleManager,
}

impl ApplicationAppearance {
    pub fn install() -> Self {
        let appearance = Self {
            override_provider: gtk::CssProvider::new(),
            dynamic_provider: gtk::CssProvider::new(),
            dynamic_palette: RefCell::new(None),
            dynamic_intensity: std::cell::Cell::new(None),
            themes: RefCell::new(Vec::new()),
            errors: RefCell::new(Vec::new()),
            // A manager without a display observes the OS without forcing its scheme on the app.
            system_style: gtk::glib::Object::new(),
        };
        for error in appearance.reload() {
            tracing::warn!(%error, "could not load theme");
        }
        let override_provider = &appearance.override_provider;
        let Some(display) = gtk::gdk::Display::default() else {
            return appearance;
        };

        // libadwaita leaves its stylesheet out under a forced GTK_THEME, and with it the colors
        // style.css reads. The built-in Light and Dark palettes stand in below every provider.
        let fallback_provider = gtk::CssProvider::new();
        gtk::style_context_add_provider_for_display(
            &display,
            &fallback_provider,
            gtk::STYLE_PROVIDER_PRIORITY_FALLBACK,
        );
        let palettes = {
            let themes = appearance.themes.borrow();
            [Mode::Light, Mode::Dark].map(|mode| {
                format!(
                    ":root {{\n{}}}\n",
                    palette_css(
                        &themes,
                        &themes[usize::from(mode == Mode::Dark)],
                        None,
                        AccentPreference::Blue,
                    )
                )
            })
        };
        let apply_fallback = move |style: &adw::StyleManager| {
            fallback_provider.load_from_string(&palettes[usize::from(style.is_dark())]);
        };
        let style = adw::StyleManager::default();
        apply_fallback(&style);
        style.connect_dark_notify(apply_fallback);

        let base_provider = gtk::CssProvider::new();
        // A provider answers its color scheme and contrast queries from its own properties, not
        // from libadwaita's, so style.css's and the theme's follow the style manager.
        let follow_style = {
            let providers = [base_provider.clone(), override_provider.clone()];
            move |style: &adw::StyleManager| {
                for provider in &providers {
                    provider.set_prefers_color_scheme(if style.is_dark() {
                        gtk::InterfaceColorScheme::Dark
                    } else {
                        gtk::InterfaceColorScheme::Light
                    });
                    provider.set_prefers_contrast(if style.is_high_contrast() {
                        gtk::InterfaceContrast::More
                    } else {
                        gtk::InterfaceContrast::NoPreference
                    });
                }
            }
        };
        follow_style(&style);
        style.connect_dark_notify(follow_style.clone());
        style.connect_high_contrast_notify(follow_style);
        base_provider.load_from_resource("/app/rufin/rufin/ui/style.css");
        gtk::style_context_add_provider_for_display(
            &display,
            &base_provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        let size_provider = gtk::CssProvider::new();
        size_provider.load_from_string(&crate::widgets::display::size_css());
        gtk::style_context_add_provider_for_display(
            &display,
            &size_provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
        );
        gtk::style_context_add_provider_for_display(
            &display,
            override_provider,
            gtk::STYLE_PROVIDER_PRIORITY_USER + 1,
        );
        gtk::style_context_add_provider_for_display(
            &display, &appearance.dynamic_provider, gtk::STYLE_PROVIDER_PRIORITY_USER + 3,
        );
        let motion_provider = gtk::CssProvider::new();
        gtk::style_context_add_provider_for_display(
            &display,
            &motion_provider,
            gtk::STYLE_PROVIDER_PRIORITY_USER + 2,
        );
        let gtk_settings = gtk::Settings::for_display(&display);
        let apply_motion = move |settings: &gtk::Settings| {
            motion_provider.load_from_string(if settings.is_gtk_enable_animations() {
                ""
            } else {
                "* { transition: none; animation: none; }"
            });
        };
        apply_motion(&gtk_settings);
        gtk_settings.connect_gtk_enable_animations_notify(apply_motion);

        appearance
    }

    /// Returns the published, contrast-adjusted album accent without looking at
    /// artwork again. The glow and vinyl surfaces can reuse it at frame rate.
    pub(crate) fn freequency_accent(&self) -> Option<[f32; 3]> {
        self.dynamic_palette.borrow().as_ref().map(|(accent, _)|
            accent.map(|c| f32::from(c) / 255.0))
    }

    pub(crate) fn set_freequency_accent(
        &self, colors: Option<([f32; 3], [f32; 3])>,
        intensity: FreequencyIntensity, high_contrast: bool,
    ) {
        let palette = colors.map(|(accent, foreground)| (
            accent.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8),
            foreground.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8),
        ));
        let profile = Some((intensity, high_contrast));
        if *self.dynamic_palette.borrow() == palette
            && self.dynamic_intensity.get() == profile
        {
            return;
        }
        self.dynamic_palette.replace(palette);
        self.dynamic_intensity.set(profile);
        let (tint, glow, lyrics) = if high_contrast {
            (0, 0, 72)
        } else {
            (intensity.surface_tint(), (intensity.glow_strength() * 35.0).round() as u8,
                intensity.lyrics_share())
        };
        let accent = palette.map_or_else(String::new, |([r,g,b],[fr,fg,fb])| format!(
            "--accent-bg-color: rgb({r}, {g}, {b}); --accent-color: rgb({r}, {g}, {b}); --accent-fg-color: rgb({fr}, {fg}, {fb});"
        ));
        let translation = (u16::from(lyrics) * 65 / 100) as u8;
        let css = format!(
            ".app-root {{ {accent} --freequency-surface-tint: {tint}%; --freequency-glow-tint: {glow}%; --freequency-lyrics-tint: {lyrics}%; --freequency-translation-tint: {translation}%; }}"
        );
        self.dynamic_provider.load_from_string(&css);
    }

    /// Base theme colour, independent of our dynamic CSS provider.
    pub(crate) fn freequency_theme_accent(&self, settings: &Settings) -> [f32; 3] {
        let themes = self.themes.borrow();
        let theme = settings.appearance.theme_preference.selected(&themes);
        let selected = theme.and_then(|theme| theme.accent(
            settings.appearance.theme_accents.get(&theme.id).map(String::as_str)))
            .map(|accent| accent.color.as_str())
            .or_else(|| settings.appearance.accent_preference.color())
            .or_else(|| theme.and_then(|theme| theme.colors.get("accent-bg-color").map(String::as_str)));
        let color = selected.and_then(|value| gtk::gdk::RGBA::parse(value).ok())
            .unwrap_or_else(|| adw::StyleManager::default().accent_color_rgba());
        [color.red(), color.green(), color.blue()]
    }

    /// Compare accent text with the actual pane colours of the selected theme.
    /// Unparseable CSS expressions fall back to the relevant light/dark surface.
    pub(crate) fn freequency_contrast_surfaces(&self, settings: &Settings) -> Vec<[f32; 3]> {
        let themes = self.themes.borrow();
        let dark = adw::StyleManager::default().is_dark();
        let fallback = if dark { [0.15; 3] } else { [0.94; 3] };
        let theme = settings.appearance.theme_preference.selected(&themes)
            .or_else(|| themes.get(usize::from(dark)));
        let Some(theme) = theme else { return vec![fallback] };
        let colors = theme.colors(&themes, settings.appearance.theme_accents
            .get(&theme.id).map(String::as_str));
        ["window-bg-color", "view-bg-color", "card-bg-color", "sidebar-bg-color",
         "secondary-sidebar-bg-color", "shell-panes-bg-color"]
            .into_iter()
            .map(|key| colors.get(key).and_then(|value| gtk::gdk::RGBA::parse(value).ok())
                .map_or(fallback, |color| [color.red(), color.green(), color.blue()]))
            .collect()
    }

    pub fn folder() -> PathBuf {
        rufin_core::paths::roots().config_dir().join("themes")
    }

    pub fn reload(&self) -> Vec<String> {
        let (custom, mut errors) = rufin_core::themes::custom(&Self::folder());
        let mut themes = rufin_core::themes::builtins();
        for theme in custom {
            let provider = gtk::CssProvider::new();
            let failures = std::rc::Rc::new(RefCell::new(Vec::new()));
            let output = failures.clone();
            provider.connect_parsing_error(move |_, _, error| {
                if error.is::<gtk::CssParserError>() {
                    output.borrow_mut().push(error.to_string());
                }
            });
            // Parse values as colors too: custom property declarations alone accept invalid colors.
            let colors = theme
                .colors
                .iter()
                .filter(|(key, _)| key.ends_with("-color"))
                .map(|(_, value)| value)
                .chain(
                    theme
                        .accents
                        .iter()
                        .flat_map(|accent| [&accent.color, &accent.foreground]),
                );
            let mut css = format!(
                ":root {{ {} }}",
                palette_css(&themes, &theme, None, AccentPreference::System)
            );
            for color in colors {
                css.push_str(&format!("* {{ color: {color}; }}"));
            }
            provider.load_from_string(&css);
            if failures.borrow().is_empty() {
                themes.push(theme);
            } else {
                errors.push(format!("{}: {}", theme.name, failures.borrow().join("\n")));
            }
        }
        *self.themes.borrow_mut() = themes;
        *self.errors.borrow_mut() = errors.clone();
        errors
    }

    pub fn apply(&self, settings: &Settings) {
        if let Some(gtk_settings) = gtk::Settings::default() {
            if settings.application.decorative_motion_reduced() {
                gtk_settings.set_gtk_enable_animations(false);
            } else {
                gtk_settings.reset_property("gtk-enable-animations");
            }
        }
        crate::widgets::artwork::set_fit_covers(settings.application.fit_covers);
        // Grids read these from their window, so a change shows on every cover at once.
        for window in gtk::Window::list_toplevels() {
            for (class, on) in [
                (
                    crate::widgets::cover_controls::GRID_FAVORITE_BADGES_CLASS,
                    settings.application.grid_favorite_badges,
                ),
                (
                    crate::widgets::cover_controls::GRID_STAR_RATINGS_CLASS,
                    settings.application.grid_star_ratings,
                ),
                (
                    crate::widgets::cover_controls::FIT_COVERS_CLASS,
                    settings.application.fit_covers,
                ),
            ] {
                if on {
                    gtk::prelude::WidgetExt::add_css_class(&window, class);
                } else {
                    gtk::prelude::WidgetExt::remove_css_class(&window, class);
                }
            }
        }
        let themes = self.themes.borrow();
        adw::StyleManager::default()
            .set_color_scheme(color_scheme(&settings.appearance.theme_preference, &themes));
        let mut css = appearance_override_css(settings, &themes);
        let material = match &settings.appearance.theme_preference {
            ThemePreference::Named(id) if id == "builtin:freequency-metallic" =>
                ".wide-sidebar, .compact-rail, .right-panel { background-image: linear-gradient(135deg, alpha(white, 0.07), transparent 50%, alpha(black, 0.16)); }",
            ThemePreference::Named(id) if id == "builtin:freequency-piano" =>
                ".wide-sidebar, .compact-rail, .right-panel { background-image: linear-gradient(165deg, alpha(white, 0.06), transparent 28%, alpha(black, 0.2) 80%); }",
            _ => "",
        };
        css.push_str(material);
        self.override_provider.load_from_string(&css);
    }
}

fn color_scheme(preference: &ThemePreference, themes: &[Theme]) -> adw::ColorScheme {
    match preference.selected(themes).map(|theme| theme.mode) {
        None => adw::ColorScheme::PreferLight,
        Some(Mode::Light) => adw::ColorScheme::ForceLight,
        Some(Mode::Dark) => adw::ColorScheme::ForceDark,
    }
}

fn palette_css(
    themes: &[Theme],
    theme: &Theme,
    accent: Option<&str>,
    standard_accent: AccentPreference,
) -> String {
    let colors = theme.colors(themes, accent);
    let mut css = String::new();
    for (key, value) in colors {
        css.push_str(&format!("  --{key}: {value};\n"));
    }
    if theme.accents.is_empty()
        && let Some(color) = standard_accent.color()
    {
        append_accent(&mut css, color, "#ffffff");
    }
    css
}

fn append_accent(css: &mut String, color: &str, foreground: &str) {
    css.push_str(&format!("  --accent-bg-color: {color};\n  --accent-fg-color: {foreground};\n  --accent-color: oklab(from var(--accent-bg-color) var(--standalone-color-oklab));\n"));
}

fn appearance_override_css(settings: &Settings, themes: &[Theme]) -> String {
    let mut css = String::from(":root {\n");
    let theme = settings.appearance.theme_preference.selected(themes);
    if let Some(theme) = theme {
        // Light and Dark keep inheriting the system accent when no override is selected.
        if matches!(
            settings.appearance.theme_preference,
            ThemePreference::Light | ThemePreference::Dark
        ) {
            for (key, value) in &theme.colors {
                css.push_str(&format!("  --{key}: {value};\n"));
            }
        } else {
            css.push_str(&palette_css(
                themes,
                theme,
                settings
                    .appearance
                    .theme_accents
                    .get(&theme.id)
                    .map(String::as_str),
                settings.appearance.accent_preference,
            ));
        }
    }
    if (theme.is_none()
        || !matches!(
            settings.appearance.theme_preference,
            ThemePreference::Named(_)
        ))
        && let Some(color) = settings.appearance.accent_preference.color()
    {
        append_accent(&mut css, color, "#ffffff");
    }
    let panes = |theme: &Theme| {
        let style = settings
            .appearance
            .theme_panes
            .get(&theme.id)
            .copied()
            .unwrap_or_default();
        rufin_core::themes::pane_colors(style)
            .iter()
            .map(|(key, value)| format!("  {key}: {value};\n"))
            .collect::<String>()
    };
    if let Some(theme) = theme {
        css.push_str(&panes(theme));
    }
    let lyrics = &settings.lyrics;
    if let Some(color) = lyrics.preferences.effective_original_color() {
        css.push_str("  --lyrics-highlight-color: ");
        css.push_str(color);
        css.push_str(";\n");
    }
    css.push_str("}\n");
    // Use rules evaluated on the actual pane so dynamic accent intensity stays in scope.
    use rufin_core::lyrics::LyricsColorMode;
    match lyrics.preferences.effective_color_mode() {
        LyricsColorMode::Adaptive => {}
        LyricsColorMode::Uniform => css.push_str(
            ".lyrics-line.lyrics-translation { color: var(--window-fg-color); }
             .lyrics-row-active .lyrics-line.lyrics-translation { color: color-mix(in srgb, var(--accent-color) var(--freequency-lyrics-tint), var(--window-fg-color)); }
"
        ),
        LyricsColorMode::Custom => {
            if let Some(color) = lyrics.preferences.effective_translation_color() {
                css.push_str(&format!(
                    ":root {{ --lyrics-translation-color: {color}; }}
                     .lyrics-row-active .lyrics-line.lyrics-translation {{ color: color-mix(in srgb, var(--lyrics-translation-color) var(--freequency-lyrics-tint), var(--window-fg-color)); }}
"
                ));
            }
        }
    }
    // System shows Light's panes or Dark's, as it shows their colors.
    if theme.is_none() {
        for (scheme, theme) in [("light", &themes[0]), ("dark", &themes[1])] {
            css.push_str(&format!(
                "@media (prefers-color-scheme: {scheme}) {{\n:root {{\n{}}}\n}}\n",
                panes(theme)
            ));
        }
    }
    let preferences = &lyrics.preferences;
    // The current line is drawn at the chosen size, the others smaller and fainter, each from
    // the side the lines are aligned to.
    css.push_str(&format!(
        ".lyrics-line {{ opacity: {}; transform: scale({}); transform-origin: {} center; }}\n\
         .lyrics-row-active .lyrics-line {{ opacity: 1; transform: none; }}\n\
         .lyrics-row {{ padding-top: {spacing}px; padding-bottom: {spacing}px; }}\n",
        preferences.inactive_lyrics_opacity,
        preferences.inactive_lyrics_scale,
        match preferences.lyrics_alignment {
            rufin_core::lyrics::LyricsAlignment::Start => "left",
            rufin_core::lyrics::LyricsAlignment::Center => "center",
            rufin_core::lyrics::LyricsAlignment::End => "right",
        },
        spacing = f64::from(preferences.lyrics_line_spacing) / 2.0,
    ));
    for (scope, family, size) in [
        (
            ".lyrics-sidebar",
            &lyrics.preferences.lyrics_font_family,
            lyrics.preferences.lyrics_font_size,
        ),
        (
            ".lyrics-fullscreen",
            &lyrics.preferences.fullscreen_lyrics_font_family,
            lyrics.preferences.fullscreen_lyrics_font_size,
        ),
    ] {
        let selectors = [
            ".lyrics-line",
            ".lyrics-instrumental",
            ".lyrics-furigana",
            ".lyrics-romanization",
            ".lyrics-reading-surface",
            ".lyrics-cue",
            ".lyrics-translation",
        ]
        .map(|class| format!("{scope} {class}"))
        .join(", ");
        if let Some(family) = family.as_deref() {
            css.push_str(&selectors);
            css.push_str(" { font-family: '");
            css.push_str(&family.replace('\\', "\\\\").replace('\'', "\\'"));
            css.push_str("', sans-serif; }\n");
        }
        if let Some(size) = size {
            // The setting is in pixels at the default text scale; points follow the text scale.
            let points = f64::from(size) * 0.75;
            // Romaji and translations keep their share of the lyrics' size.
            let companion = points * LYRICS_COMPANION_SCALE;
            css.push_str(&format!(
                "{scope} .lyrics-line, {scope} .lyrics-instrumental {{ font-size: {points}pt; }}\n\
                 {scope} .lyrics-romanization, {scope} .lyrics-translation {{ font-size: {companion}pt; }}\n"
            ));
        }
    }
    css
}

/// The size of a line's romaji and translation, as a share of the line's: the stylesheet's
/// 11.25pt under 14.25pt.
const LYRICS_COMPANION_SCALE: f64 = 11.25 / 14.25;

#[cfg(test)]
mod tests {
    use super::*;

    fn css(theme: ThemePreference, accent: AccentPreference) -> String {
        let settings = Settings {
            appearance: rufin_core::settings::AppearancePreferences {
                theme_preference: theme,
                accent_preference: accent,
                ..Default::default()
            },
            ..Settings::default()
        };
        appearance_override_css(&settings, &rufin_core::themes::builtins())
    }

    #[test]
    fn theme_preferences_map_to_explicit_application_color_schemes() {
        assert_eq!(
            color_scheme(&ThemePreference::System, &rufin_core::themes::builtins()),
            adw::ColorScheme::PreferLight
        );
        assert_eq!(
            color_scheme(&ThemePreference::Light, &rufin_core::themes::builtins()),
            adw::ColorScheme::ForceLight
        );
        assert_eq!(
            color_scheme(&ThemePreference::Dark, &rufin_core::themes::builtins()),
            adw::ColorScheme::ForceDark
        );
    }

    #[test]
    fn system_appearance_only_overrides_lyrics_tokens() {
        let css = css(ThemePreference::System, AccentPreference::System);
        assert!(!css.contains("--lyrics-highlight-color"));
        assert!(!css.contains("--window-bg-color"));
        assert!(!css.contains("--accent-bg-color"));
    }

    #[test]
    fn freequency_bilingual_color_css_respects_mode_and_custom_fallback() {
        use rufin_core::lyrics::LyricsColorMode;
        let mut settings = Settings::default();
        settings.lyrics.preferences.lyrics_highlight_color = Some("#aabbcc".into());
        settings.lyrics.preferences.lyrics_translation_color = Some("#112233".into());
        let themes = rufin_core::themes::builtins();
        let css = appearance_override_css(&settings, &themes);
        assert!(css.contains("--lyrics-highlight-color: #aabbcc"));
        assert!(css.contains("--lyrics-translation-color: #112233"));
        settings.lyrics.preferences.lyrics_color_mode = Some(LyricsColorMode::Uniform);
        let css = appearance_override_css(&settings, &themes);
        assert!(css.contains(".lyrics-line.lyrics-translation { color: var(--window-fg-color); }"));
        assert!(!css.contains("#aabbcc"));
        assert!(!css.contains("#112233"));
        settings.lyrics.preferences.lyrics_color_mode = Some(LyricsColorMode::Adaptive);
        let css = appearance_override_css(&settings, &themes);
        assert!(!css.contains("--lyrics-highlight-color"));
        assert!(!css.contains("--lyrics-translation-color"));
    }

    #[test]
    fn explicit_color_schemes_override_surface_tokens_only() {
        let light = css(ThemePreference::Light, AccentPreference::System);
        assert!(light.contains("--window-bg-color: #fafafb"));
        assert!(light.contains("--view-bg-color: #ffffff"));
        assert!(!light.contains("--accent-bg-color"));

        let dark = css(ThemePreference::Dark, AccentPreference::System);
        assert!(dark.contains("--window-bg-color: #222226"));
        assert!(dark.contains("--view-bg-color: #1d1d20"));
        assert!(!dark.contains("--accent-bg-color"));
    }

    #[test]
    fn every_explicit_accent_overrides_the_accent_tokens() {
        let expected = [
            (AccentPreference::Blue, "#3584e4"),
            (AccentPreference::Teal, "#2190a4"),
            (AccentPreference::Green, "#3a944a"),
            (AccentPreference::Yellow, "#c88800"),
            (AccentPreference::Orange, "#ed5b00"),
            (AccentPreference::Red, "#e62d42"),
            (AccentPreference::Pink, "#d56199"),
            (AccentPreference::Purple, "#9141ac"),
            (AccentPreference::Slate, "#6f8396"),
        ];
        for (preference, color) in expected {
            let css = css(ThemePreference::System, preference);
            assert!(css.contains(&format!("--accent-bg-color: {color}")));
            assert!(css.contains("--accent-fg-color: #ffffff"));
            assert!(css.contains("--accent-color: oklab("));
            assert!(!css.contains("--window-bg-color"));
        }
    }
}
