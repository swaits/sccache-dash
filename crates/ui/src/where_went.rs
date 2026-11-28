//! Where compiles went: one bar split by outcome, why some could not be
//! cached, and how each language fared.

use eframe::egui::{self, Layout, RichText, Ui};
use sccache_dash_api::View;

use crate::fmt;
use crate::style;

pub fn section(ui: &mut Ui, view: &View, dark: bool) {
    let totals = &view.totals;
    let built = totals.executed.saturating_sub(totals.hits);
    let errors = totals.timeouts + totals.errors();
    let parts: [(&'static str, u64, egui::Color32); 6] = [
        ("From cache", totals.hits, style::CACHE),
        ("Built", built, style::BUILT),
        ("Not cacheable", totals.not_cacheable, style::NOT_CACHEABLE),
        ("Unsupported compiler", totals.unsupported_compiler, style::UNSUPPORTED),
        ("Not a compile", totals.not_compile, style::NOT_COMPILE),
        ("Errors and timeouts", errors, style::ERRORS),
    ];
    let [_, _, bad] = style::marks(dark);

    style::section(ui, "where", "Where compiles went", |ui| {
        let total = parts.iter().map(|(_, count, _)| count).sum::<u64>().max(totals.requests);
        style::stacked_bar(ui, 22.0, &parts, total);
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            for (name, count, color) in parts {
                style::swatch(ui, color);
                let name = if name == "Errors and timeouts" && count > 0 {
                    RichText::new(name).color(bad)
                } else {
                    RichText::new(name)
                };
                ui.label(name);
                ui.label(
                    RichText::new(format!("{} · {}", fmt::count(count), fmt::share(count, totals.requests)))
                        .weak(),
                );
                ui.add_space(8.0);
            }
        });

        if !view.not_cached.is_empty() {
            ui.add_space(6.0);
            ui.label(RichText::new("Why compiles could not be cached").strong());
            egui::Grid::new("not-cached-reasons")
                .num_columns(3)
                .striped(true)
                .spacing([24.0, 4.0])
                .show(ui, |ui| {
                    for (reason, count) in &view.not_cached {
                        ui.label(reason);
                        right(ui, fmt::count(*count));
                        right(ui, fmt::share(*count, totals.not_cacheable));
                    }
                });
        }

        if !view.languages.is_empty() {
            ui.add_space(6.0);
            ui.label(RichText::new("By language").strong());
            languages(ui, view);
        }
    });
}

/// Text pushed to the right edge of its cell.
fn right(ui: &mut Ui, text: impl Into<RichText>) {
    ui.with_layout(Layout::right_to_left(egui::Align::Min), |ui| {
        ui.label(text.into());
    });
}

/// Text at the left of a cell of a fixed width, cut short if it is too long.
fn left(ui: &mut Ui, text: impl Into<RichText>, width: f32) {
    let height = ui.text_style_height(&egui::TextStyle::Body);
    ui.allocate_ui_with_layout(
        egui::vec2(width, height),
        Layout::left_to_right(egui::Align::Min),
        |ui| {
            ui.add(egui::Label::new(text.into()).truncate());
        },
    );
}

/// One row per language: hits, misses, errors, hit rate and a small bar.
fn languages(ui: &mut Ui, view: &View) {
    let narrow = ui.available_width() < 480.0;
    let (name_width, bar_width) = if narrow { (72.0, 56.0) } else { (120.0, 160.0) };
    let text_color = ui.visuals().text_color();
    let dark = ui.visuals().dark_mode;
    egui::Grid::new("languages")
        .num_columns(6)
        .striped(true)
        .spacing([12.0, 2.0])
        .show(ui, |ui| {
            ui.label("");
            right(ui, RichText::new("Hits").small().weak());
            right(ui, RichText::new("Misses").small().weak());
            right(ui, RichText::new("Errors").small().weak());
            right(ui, RichText::new("Hit rate").small().weak());
            ui.label("");
            for language in &view.languages {
                left(ui, RichText::new(&language.name).strong(), name_width);
                right(ui, RichText::new(fmt::count(language.hits)));
                right(ui, RichText::new(fmt::count(language.misses)));
                right(
                    ui,
                    RichText::new(fmt::count(language.errors))
                        .color(if language.errors > 0 { style::marks(dark)[2] } else { text_color }),
                );
                let rate = crate::overtime::hit_rate(language.hits, language.misses);
                right(
                    ui,
                    RichText::new(fmt::percent(rate)).color(style::hit_rate_color(rate, dark)),
                );
                let hits = language.hits;
                let misses = language.misses;
                ui.allocate_ui_with_layout(
                    egui::vec2(bar_width, 16.0),
                    Layout::left_to_right(egui::Align::Center),
                    |ui| style::hit_bar(ui, bar_width, hits, misses),
                );
            }
        });
}
