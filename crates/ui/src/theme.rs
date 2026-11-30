//! Every colour, size, spacing and font of the page, in one place. A change of
//! taste is an edit in this file and nowhere else.
//!
//! The type is Inter and JetBrains Mono (both under the SIL Open Font License;
//! the licence files sit beside the font files in `assets/`).

use eframe::egui::{self, Color32, FontFamily, FontId, RichText, TextStyle};

pub static INTER_REGULAR_TTF: &[u8] = include_bytes!("../assets/Inter-Regular.ttf");
pub static INTER_MEDIUM_TTF: &[u8] = include_bytes!("../assets/Inter-Medium.ttf");
pub static INTER_SEMIBOLD_TTF: &[u8] = include_bytes!("../assets/Inter-SemiBold.ttf");
pub static MONO_REGULAR_TTF: &[u8] = include_bytes!("../assets/JetBrainsMono-Regular.ttf");
pub static MONO_MEDIUM_TTF: &[u8] = include_bytes!("../assets/JetBrainsMono-Medium.ttf");

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// The colours of one theme. State colours (`good`, `warn`, `bad`) are used
/// only for state; the series colours only for the five outcomes of a compile.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub dark: bool,
    pub page: Color32,
    pub panel: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    /// Hairlines inside a panel: between table rows and across a chart.
    pub grid: Color32,
    /// The recessed track of a bar, and of a control.
    pub track: Color32,
    /// A control under the pointer.
    pub hover: Color32,
    pub good: Color32,
    pub warn: Color32,
    pub bad: Color32,
    pub from_cache: Color32,
    pub built: Color32,
    pub not_cacheable: Color32,
    pub unsupported: Color32,
    pub not_compile: Color32,
    /// Selected controls.
    pub accent: Color32,
    /// Text on the accent: what a selected control says.
    pub on_accent: Color32,
    /// Amber as text and lines: the hero figures and key lines (darker in the light theme to pass contrast).
    pub hero: Color32,
    /// The tint over time nothing was recorded in.
    pub unrecorded: Color32,
    /// The line of the mean, the median and the p90 on a build-time histogram.
    pub mean: Color32,
    pub median: Color32,
    pub p90: Color32,
}

pub const DARK: Palette = Palette {
    dark: true,
    page: rgb(0x0f0f10),
    panel: rgb(0x161617),
    border: rgb(0x2a2a2c),
    text: rgb(0xe8e6e1),
    muted: rgb(0x8f8d87),
    grid: rgb(0x1f1f21),
    track: rgb(0x1b1b1d),
    hover: rgb(0x1f1f21),
    good: rgb(0x3ecf8e),
    warn: rgb(0xffb000),
    bad: rgb(0xff5f56),
    from_cache: rgb(0x3ecf8e),
    built: rgb(0x5b8def),
    not_cacheable: rgb(0x8a8a8f),
    unsupported: rgb(0x5f5f64),
    not_compile: rgb(0x424246),
    accent: rgb(0xffb000),
    on_accent: rgb(0x0f0f10),
    hero: rgb(0xffb000),
    unrecorded: Color32::from_rgba_premultiplied(14, 14, 14, 14),
    mean: rgb(0xe8e6e1),
    median: rgb(0xffb000),
    p90: rgb(0x8a8a8f),
};

pub const LIGHT: Palette = Palette {
    dark: false,
    page: rgb(0xf6f3ec),
    panel: rgb(0xfffdf8),
    border: rgb(0xd5cfc1),
    text: rgb(0x1d1b17),
    muted: rgb(0x6a655b),
    grid: rgb(0xe6e1d6),
    track: rgb(0xebe6da),
    hover: rgb(0xe9e4d8),
    good: rgb(0x1a8f5a),
    warn: rgb(0xb87400),
    bad: rgb(0xc62f26),
    from_cache: rgb(0x1f9d63),
    built: rgb(0x2f63d0),
    not_cacheable: rgb(0x7a766c),
    unsupported: rgb(0xa39f94),
    not_compile: rgb(0xc2beb2),
    accent: rgb(0xffb000),
    on_accent: rgb(0x1d1b17),
    hero: rgb(0x8a5600),
    unrecorded: Color32::from_rgba_premultiplied(0, 0, 0, 16),
    mean: rgb(0x1d1b17),
    median: rgb(0x8a5600),
    p90: rgb(0x7a766c),
};

/// The palette of the theme being drawn.
pub fn of(dark: bool) -> &'static Palette {
    if dark {
        &DARK
    } else {
        &LIGHT
    }
}

/// The palette of the theme `ctx` is drawing in.
pub fn ctx(ctx: &egui::Context) -> &'static Palette {
    of(ctx.theme() == egui::Theme::Dark)
}

/// The palette of the theme `ui` is drawing in.
pub fn ui(ui: &egui::Ui) -> &'static Palette {
    ctx(ui.ctx())
}

/// A colour made see-through: `color` over the panel at `share` of its strength.
pub fn tint(color: Color32, share: f32) -> Color32 {
    let alpha = (share.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_premultiplied(color.r(), color.g(), color.b(), alpha)
}

/// Font sizes in pixels. There are no others.
pub mod px {
    /// Panel titles, table heads and small labels: upper case, letter-spaced.
    pub const TITLE: f32 = 11.0;
    /// Text, and the controls.
    pub const BODY: f32 = 13.0;
    /// Small print.
    pub const SMALL: f32 = 11.0;
    /// The number on a stat card.
    pub const CARD_NUMBER: f32 = 22.0;
    /// The three figures of the headline panel.
    pub const HEADLINE: f32 = 56.0;
}

/// Space in pixels.
pub mod space {
    pub const PAGE_MARGIN: f32 = 16.0;
    /// Between panels, and between cards.
    pub const PANEL_GAP: f32 = 24.0;
    /// Between the controls of the top bar.
    pub const TOOL_GAP: f32 = 8.0;
    /// Panels have no side padding: their content lines up with the hairline above it.
    pub const PANEL_PADDING: f32 = 0.0;
    /// Room between a panel's top hairline and its title, and under its content.
    pub const PANEL_PAD_Y: f32 = 12.0;
    pub const PANEL_RADIUS: f32 = 0.0;
    pub const CONTROL_RADIUS: f32 = 2.0;
    /// Between items that follow each other in a panel.
    pub const ITEM: f32 = 8.0;
    /// Between lines of one paragraph.
    pub const LINE: f32 = 3.0;
    /// One table row.
    pub const ROW: f32 = 24.0;
    /// Space either side of the text in a table cell.
    pub const CELL_PAD: f32 = 8.0;
    /// The narrowest the label column of a table gets before its text is cut.
    pub const LABEL_MIN: f32 = 72.0;
    pub const CONTROL_HEIGHT: f32 = 24.0;
    pub const CONTROL_PAD: f32 = 9.0;
    pub const TITLE_SPACING: f32 = 0.8;
    pub const TOOLBAR_NOTE_WIDTH: f32 = 150.0;
    /// Between a raw counter's key and its value.
    pub const KEY_VALUE_GAP: f32 = 16.0;
    /// Room under a title before the panel's content.
    pub const UNDER_TITLE: f32 = 8.0;
    /// Room between titled parts of one panel.
    pub const BETWEEN_PARTS: f32 = 14.0;
}

/// How the page is laid out, in pixels of window width.
pub mod layout {
    /// From this width the page has three columns of panels.
    pub const THREE_COLUMNS_FROM: f32 = 1100.0;
    /// From this width it has two; below it, one.
    pub const TWO_COLUMNS_FROM: f32 = 700.0;
    /// How many columns of key/value lines the raw counters run in, per page column.
    pub const RAW_LINE_WIDTH: f32 = 400.0;

    pub const TOOLBAR_HEIGHT: f32 = 24.0;
    /// The hero band on a wide page: caption row, one row of figures and the storage line.
    pub const HEADLINE_HEIGHT: f32 = 296.0;
    /// A hero figure: the number, its caption, the trend line and two lines of small print.
    pub const FIGURE_HEIGHT: f32 = 176.0;
    /// One row of the counter strip.
    pub const STRIP_ROW_HEIGHT: f32 = 92.0;
    /// "Where compiles went": its bar, legend and the "of the built" line.
    pub const WHERE_FIXED_HEIGHT: f32 = 212.0;
    /// "Why compiles were not cacheable" needs this much beside its reasons: padding, title and the room under it.
    pub const REASONS_FIXED_HEIGHT: f32 = 56.0;
    /// From this panel width the "By language" table has room for its hit-rate bars.
    pub const LANGUAGE_BARS_FROM: f32 = 380.0;
    /// "By language" needs this much beside its rows.
    pub const LANGUAGES_FIXED_HEIGHT: f32 = 50.0;
    /// "Speed" needs this much beside its histograms.
    pub const SPEED_FIXED_HEIGHT: f32 = 240.0;
    /// "Speed" needs this much per language with a histogram.
    pub const HISTOGRAM_HEIGHT: f32 = 85.0;
    /// A panel of one time chart: padding, title, plot and legend.
    pub const CHART_PANEL_HEIGHT: f32 = 306.0;
}

/// Drawings inside panels, in pixels.
pub mod drawing {
    pub const CHART_HEIGHT: f32 = 240.0;
    /// The trend line under a headline figure.
    pub const SPARKLINE: f32 = 36.0;
    pub const BUILD_HISTOGRAM: f32 = 44.0;
    pub const BUILD_AXIS: f32 = 14.0;
    pub const STACKED_BAR: f32 = 22.0;
    pub const SPEED_BAR: f32 = 10.0;
    pub const USAGE_BAR: f32 = 4.0;
    pub const HIT_BAR: f32 = 72.0;
    pub const HIT_BAR_HEIGHT: f32 = 6.0;
    pub const LEGEND_SWATCH: f32 = 10.0;
    pub const KEY_SWATCH: f32 = 14.0;
    pub const SEVERITY_DOT: f32 = 8.0;
    /// Share of the range's length left empty either side of a chart, so the
    /// first and last time label sit inside the plot.
    pub const CHART_SIDE_AIR: f64 = 0.035;
}

/// A hit rate is good from this share of compiles, and worth a look from the next.
pub mod state {
    pub const HIT_RATE_GOOD: f64 = 0.7;
    pub const HIT_RATE_WARN: f64 = 0.4;
    /// A cache this full is shown in the bad colour.
    pub const CACHE_FULL: f64 = 0.95;
}

// The font families, by name.
pub const REGULAR: &str = "inter-regular";
pub const MEDIUM: &str = "inter-medium";
pub const SEMIBOLD: &str = "inter-semibold";
pub const MONO: &str = "jetbrains-mono";
pub const MONO_MEDIUM: &str = "jetbrains-mono-medium";

// The text styles beyond egui's own, by name.
pub const TITLE_STYLE: &str = "title";
pub const CARD_STYLE: &str = "card-number";
pub const HEADLINE_STYLE: &str = "headline-number";

pub fn medium_family() -> FontFamily {
    FontFamily::Name(MEDIUM.into())
}

pub fn semibold_family() -> FontFamily {
    FontFamily::Name(SEMIBOLD.into())
}

pub fn mono_medium_family() -> FontFamily {
    FontFamily::Name(MONO_MEDIUM.into())
}

/// Text of `size` in Inter Medium.
pub fn medium(size: f32) -> FontId {
    FontId::new(size, medium_family())
}

/// Text of `size` in Inter SemiBold.
pub fn semibold(size: f32) -> FontId {
    FontId::new(size, semibold_family())
}

/// A number of `size`: JetBrains Mono Medium.
pub fn number_font(size: f32) -> FontId {
    FontId::new(size, mono_medium_family())
}

/// The font of panel titles and table heads.
pub fn title_font() -> FontId {
    semibold(px::TITLE)
}

fn families() -> egui::FontDefinitions {
    use std::sync::Arc;
    let mut fonts = egui::FontDefinitions::default();
    for (name, data) in [
        (REGULAR, INTER_REGULAR_TTF),
        (MEDIUM, INTER_MEDIUM_TTF),
        (SEMIBOLD, INTER_SEMIBOLD_TTF),
        (MONO, MONO_REGULAR_TTF),
        (MONO_MEDIUM, MONO_MEDIUM_TTF),
    ] {
        fonts
            .font_data
            .insert(name.to_owned(), Arc::new(egui::FontData::from_static(data)));
    }
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, REGULAR.to_owned());
    fonts
        .families
        .entry(FontFamily::Monospace)
        .or_default()
        .insert(0, MONO.to_owned());
    fonts
        .families
        .insert(medium_family(), vec![MEDIUM.to_owned()]);
    fonts
        .families
        .insert(semibold_family(), vec![SEMIBOLD.to_owned()]);
    fonts
        .families
        .insert(mono_medium_family(), vec![MONO_MEDIUM.to_owned()]);
    fonts
}

fn text_styles() -> std::collections::BTreeMap<TextStyle, FontId> {
    [
        (TextStyle::Small, FontId::proportional(px::SMALL)),
        (TextStyle::Body, FontId::proportional(px::BODY)),
        (TextStyle::Button, medium(px::BODY)),
        (TextStyle::Heading, semibold(px::BODY)),
        (TextStyle::Monospace, FontId::monospace(px::BODY)),
        (TextStyle::Name(TITLE_STYLE.into()), title_font()),
        (
            TextStyle::Name(CARD_STYLE.into()),
            number_font(px::CARD_NUMBER),
        ),
        (
            TextStyle::Name(HEADLINE_STYLE.into()),
            number_font(px::HEADLINE),
        ),
    ]
    .into_iter()
    .collect()
}

fn visuals(p: &Palette) -> egui::Visuals {
    use egui::style::WidgetVisuals;
    use egui::{CornerRadius, Stroke};
    let mut visuals = if p.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.override_text_color = Some(p.text);
    visuals.panel_fill = p.page;
    visuals.window_fill = p.panel;
    visuals.window_stroke = Stroke::new(1.0, p.border);
    visuals.extreme_bg_color = p.track;
    visuals.faint_bg_color = p.hover;
    visuals.selection.bg_fill = tint(p.accent, 0.35);
    visuals.selection.stroke = Stroke::new(1.0, p.accent);
    visuals.hyperlink_color = p.accent;
    visuals.warn_fg_color = p.warn;
    visuals.error_fg_color = p.bad;

    let control = |fill, stroke, text: Color32| WidgetVisuals {
        corner_radius: CornerRadius::same(space::CONTROL_RADIUS as u8),
        bg_fill: fill,
        weak_bg_fill: fill,
        bg_stroke: Stroke::new(1.0, stroke),
        fg_stroke: Stroke::new(1.0, text),
        expansion: 0.0,
    };
    visuals.widgets.noninteractive = control(p.track, p.border, p.muted);
    visuals.widgets.inactive = control(Color32::TRANSPARENT, p.border, p.text);
    visuals.widgets.hovered = control(p.hover, p.muted, p.text);
    visuals.widgets.active = control(tint(p.accent, 0.25), p.accent, p.text);
    visuals.widgets.open = control(p.hover, p.muted, p.text);
    visuals
}

/// Put the fonts, text styles, spacing and both themes' colours on the page.
pub fn install(ctx: &egui::Context) {
    ctx.set_fonts(families());
    ctx.all_styles_mut(|style| {
        style.text_styles = text_styles();
        style.spacing.item_spacing = egui::vec2(space::ITEM, space::LINE);
        style.spacing.button_padding = egui::vec2(8.0, 2.0);
        style.spacing.interact_size.y = space::CONTROL_HEIGHT;
        style.spacing.indent = 12.0;
        style.visuals = visuals(of(style.visuals.dark_mode));
    });
}

/// A panel title: 11 px, upper case, letter-spaced, muted.
pub fn title(scope: &egui::Ui, text: impl AsRef<str>) -> RichText {
    RichText::new(text.as_ref().to_uppercase())
        .font(title_font())
        .color(ui(scope).muted)
        .extra_letter_spacing(space::TITLE_SPACING)
}

/// Small print in the muted colour.
pub fn small(scope: &egui::Ui, text: impl Into<String>) -> RichText {
    RichText::new(text.into())
        .font(FontId::proportional(px::SMALL))
        .color(ui(scope).muted)
}

/// Text in the body size.
pub fn body(text: impl Into<String>) -> RichText {
    RichText::new(text.into()).font(FontId::proportional(px::BODY))
}

/// Text in the body size, a little heavier.
pub fn strong(text: impl Into<String>) -> RichText {
    RichText::new(text.into()).font(semibold(px::BODY))
}

/// A number in the body size, in the mono font.
pub fn number(text: impl Into<String>) -> RichText {
    RichText::new(text.into()).font(number_font(px::BODY))
}

/// The colour of a hit rate: good, worth a look, or bad.
pub fn hit_rate_color(rate: Option<f64>, p: &Palette) -> Color32 {
    match rate {
        Some(rate) if rate >= state::HIT_RATE_GOOD => p.good,
        Some(rate) if rate >= state::HIT_RATE_WARN => p.warn,
        Some(_) => p.bad,
        None => p.muted,
    }
}

/// How many columns of panels the page has at `width`.
pub fn columns(width: f32) -> usize {
    if width >= layout::THREE_COLUMNS_FROM {
        3
    } else if width >= layout::TWO_COLUMNS_FROM {
        2
    } else {
        1
    }
}
