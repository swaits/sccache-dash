//! Speed: how long a cache fetch, a cache write and a build take on average,
//! and how build times spread for each language.

use eframe::egui::{self, Pos2, Rect, Sense, Ui};
use sccache_dash_api::{BuildTimes, View};

use crate::fmt;
use crate::style;
use crate::theme;

/// The slowest build time the axis reaches, as log10 of milliseconds (1,000 s).
const AXIS_TOP: f64 = 6.0;
/// The width of the label and of the value beside each speed bar.
const LABEL_WIDTH: f32 = 128.0;
const VALUE_WIDTH: f32 = 60.0;

pub fn section(ui: &mut Ui, view: &View) {
    let p = theme::ui(ui);
    let timing = view.timing;
    let rows = [
        ("Cache fetch (a hit)", timing.avg_hit_read_ms, p.from_cache),
        ("Cache write", timing.avg_cache_write_ms, p.muted),
        ("Compile one crate", timing.avg_compile_ms, p.built),
    ];
    for (label, ms, color) in rows {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::space::ITEM;
            let (label_rect, _) =
                ui.allocate_exact_size(egui::vec2(LABEL_WIDTH, theme::space::ROW), Sense::hover());
            let label = style::galley(ui, theme::body(label), false, f32::INFINITY);
            ui.painter().with_clip_rect(label_rect).galley(
                Pos2::new(label_rect.left(), label_rect.center().y - label.size().y / 2.0),
                label,
                p.text,
            );
            let text = ms.map_or("—".into(), |ms| fmt::duration(ms / 1000.0));
            let value = style::galley(ui, theme::number(text), false, f32::INFINITY);
            let value_rect = ui
                .allocate_exact_size(egui::vec2(VALUE_WIDTH, theme::space::ROW), Sense::hover())
                .0;
            ui.painter().with_clip_rect(value_rect).galley(
                Pos2::new(value_rect.right() - value.size().x, value_rect.center().y - value.size().y / 2.0),
                value,
                p.text,
            );
            let bar_rect = ui
                .allocate_exact_size(
                    egui::vec2(ui.available_rect_before_wrap().width(), theme::space::ROW),
                    Sense::hover(),
                )
                .0;
            let bar = Rect::from_center_size(
                bar_rect.center(),
                egui::vec2(bar_rect.width(), theme::drawing::SPEED_BAR),
            );
            style::fill_bar(ui, bar, ms.map_or(0.0, style::log_fraction), color);
        });
    }
    let hit = timing.avg_hit_read_ms;
    let write = timing.avg_cache_write_ms;
    let build = timing.avg_compile_ms;
    let sentence = if let Some(times) = faster(build, hit) {
        format!("A cache hit is about {times}x faster than compiling the crate.")
    } else if let Some(times) = faster(build, write) {
        format!("Writing to the cache is about {times}x faster than compiling the crate.")
    } else {
        "There are no timings to compare in this range.".to_owned()
    };
    ui.add_space(theme::space::ITEM);
    ui.add(egui::Label::new(theme::strong(sentence).color(p.hero)).wrap());
    ui.add(
        egui::Label::new(
            theme::small(
                ui,
                "The bars use a log scale, so a fraction of a millisecond and several seconds are \
                 both visible.",
            ),
        ),
    );

    build_times(ui, view);
}

/// `faster` is about how many times shorter than `slower`, when both are known and positive.
fn faster(slower: Option<f64>, faster: Option<f64>) -> Option<String> {
    let (slower, faster) = (slower?, faster?);
    (slower > 0.0 && faster > 0.0).then(|| fmt::round_number(slower / faster))
}

/// "How long one crate takes to compile": one histogram per language, all on the
/// same log scale of build time, with the mean, median and p90 marked.
fn build_times(ui: &mut Ui, view: &View) {
    let p = theme::ui(ui);
    let languages: Vec<&BuildTimes> = view
        .build_times
        .iter()
        .filter(|times| times.compiles > 0 && !times.bins.is_empty())
        .collect();
    if languages.is_empty() {
        return;
    }
    ui.add_space(theme::space::BETWEEN_PARTS);
    crate::overtime::part_title(ui, "How long one crate takes to compile");

    // One shared axis, from a quarter step before the fastest bin to a quarter step after the slowest.
    let (mut low, mut high) = (f64::MAX, 0.0_f64);
    for times in &languages {
        for bin in &times.bins {
            low = low.min(bin.from_ms);
            high = high.max(bin.to_ms);
        }
    }
    let low = (low.max(1.0).log10() - 0.25).max(0.0);
    let high = (high.log10() + 0.25).min(AXIS_TOP);

    for times in languages {
        ui.add_space(theme::space::ITEM);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::space::ITEM;
            ui.add(egui::Label::new(theme::strong(times.language.clone())).truncate());
            ui.add(egui::Label::new(theme::small(ui, format!("{} compiles", fmt::count(times.compiles)))).truncate());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = theme::space::ITEM;
                for (name, value, color) in [
                    ("p90", times.p90_ms, p.p90),
                    ("median", times.median_ms, p.median),
                    ("mean", times.mean_ms, p.mean),
                ] {
                    ui.label(theme::small(ui, format!("{name} {}", ms(value))).color(color));
                }
            });
        });
        histogram(ui, times, low, high, p);
        axis(ui, low, high);
    }
    ui.add(
        egui::Label::new(
            theme::small(
                ui,
                "Each point is the average of the builds that finished within one 10-second reading.",
            ),
        ),
    );
}

fn ms(value: f64) -> String {
    fmt::duration(value / 1000.0)
}

/// The bins as bars, build time along the bottom on a log scale, with a line
/// for the mean, median and p90.
fn histogram(ui: &mut Ui, times: &BuildTimes, low: f64, high: f64, p: &theme::Palette) {
    let width = ui.available_rect_before_wrap().width();
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(width, theme::drawing::BUILD_HISTOGRAM),
        Sense::hover(),
    );
    let painter = ui.painter();
    painter.hline(rect.x_range(), rect.bottom() - 0.5, egui::Stroke::new(1.0, p.grid));
    let at = |value: f64| {
        let position = ((value.max(1.0).log10() - low) / (high - low)).clamp(0.0, 1.0);
        rect.left() + rect.width() * position as f32
    };
    let top = times.bins.iter().map(|bin| bin.compiles).max().unwrap_or(0);
    for bin in &times.bins {
        if bin.compiles == 0 {
            continue;
        }
        let height = theme::drawing::BUILD_HISTOGRAM * bin.compiles as f32 / top.max(1) as f32;
        let bar = Rect::from_min_max(
            Pos2::new(at(bin.from_ms), rect.bottom() - height),
            Pos2::new((at(bin.to_ms) - 1.0).max(at(bin.from_ms) + 1.0), rect.bottom()),
        );
        painter.rect_filled(bar, 1.0, p.built);
    }
    for (value, color) in [times.mean_ms, times.median_ms, times.p90_ms].into_iter().zip([p.mean, p.median, p.p90]) {
        let x = at(value);
        painter.rect_filled(
            Rect::from_min_max(Pos2::new(x, rect.top()), Pos2::new(x + 2.0, rect.bottom())),
            0.0,
            color,
        );
    }
    response.on_hover_text(format!(
        "{} builds: mean {}, median {}, p90 {}",
        fmt::count(times.compiles),
        ms(times.mean_ms),
        ms(times.median_ms),
        ms(times.p90_ms)
    ));
}

/// The times along the bottom of a histogram: one mark every tenfold step.
fn axis(ui: &mut Ui, low: f64, high: f64) {
    let p = theme::ui(ui);
    let width = ui.available_rect_before_wrap().width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, theme::drawing::BUILD_AXIS), Sense::hover());
    let font = egui::FontId::proportional(theme::px::SMALL);
    for step in 0..=AXIS_TOP as i64 {
        let value = step as f64;
        if value < low || value > high {
            continue;
        }
        let x = rect.left() + rect.width() * ((value - low) / (high - low)) as f32;
        let text = ms(10.0_f64.powf(value));
        let galley = ui.painter().layout_no_wrap(text, font.clone(), p.muted);
        let x = x.clamp(rect.left(), rect.right() - galley.size().x);
        ui.painter().galley(Pos2::new(x, rect.center().y - galley.size().y / 2.0), galley, p.muted);
    }
}
