//! Where compiles went: one bar split by outcome, what happened inside the
//! built share, why some could not be cached, and how each language fared.

use eframe::egui::{self, RichText, Ui};
use sccache_dash_api::View;

use crate::fmt;
use crate::style;

pub fn section(ui: &mut Ui, view: &View, _dark: bool) {
    let totals = &view.totals;
    // Five shares of every compiler call; timeouts, cache errors and forced
    // recaches are inside the built share, as sccache counts them.
    let parts: [(&'static str, u64, egui::Color32); 5] = [
        ("From cache", totals.hits, style::CACHE),
        ("Built", totals.misses, style::BUILT),
        ("Not cacheable", totals.not_cacheable, style::NOT_CACHEABLE),
        ("Unsupported compiler", totals.unsupported_compiler, style::UNSUPPORTED),
        ("Not a compile", totals.not_compile, style::NOT_COMPILE),
    ];
    let all: u64 = parts.iter().map(|(_, count, _)| count).sum();
    let percents = fmt::shares(&parts.iter().map(|(_, count, _)| *count).collect::<Vec<_>>());

    style::section(ui, "where", "Where compiles went", |ui| {
        style::stacked_bar(ui, 22.0, &parts, all);
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            for ((name, count, color), percent) in parts.iter().zip(&percents) {
                style::swatch(ui, *color);
                ui.label(*name);
                ui.label(
                    RichText::new(format!("{} · {percent}%", fmt::count(*count))).weak(),
                );
                ui.add_space(8.0);
            }
        });
        ui.add(
            egui::Label::new(format!(
                "Of the built: {} timeouts, {} cache errors, {} forced recaches, {} failed to compile",
                fmt::count(totals.timeouts),
                fmt::count(totals.errors()),
                fmt::count(totals.forced_recaches),
                fmt::count(totals.compile_fails)
            ))
            .wrap(),
        );

        if !view.not_cached.is_empty() {
            ui.add_space(6.0);
            ui.label(RichText::new("Why compiles could not be cached").strong());
            let heading = |text: &'static str, share: f32, right: bool| {
                style::text_cell(RichText::new(text).small().weak(), share, right, false)
            };
            style::table_row(
                ui,
                vec![
                    heading("Reason", f32::INFINITY, false),
                    heading("Compiles", 0.16, true),
                    heading("Share", 0.12, true),
                ],
            );
            for (reason, count) in &view.not_cached {
                style::table_row(
                    ui,
                    vec![
                        style::text_cell(RichText::new(reason.as_str()), f32::INFINITY, false, false),
                        style::text_cell(RichText::new(fmt::count(*count)), 0.16, true, false),
                        style::text_cell(
                            RichText::new(fmt::share(*count, totals.not_cacheable)),
                            0.12,
                            true,
                            false,
                        ),
                    ],
                );
            }
        }

        if !view.languages.is_empty() {
            ui.add_space(6.0);
            ui.label(RichText::new("By language").strong());
            languages(ui, view);
        }
    });
}

/// Column shares for the language table: name, hits, misses, errors, hit rate.
/// The bar takes what is left, so the columns line up at every width.
const LANGUAGE_COLUMNS: [f32; 5] = [0.2, 0.16, 0.16, 0.13, 0.12];

/// One row per language: hits, misses, errors, hit rate and a small bar.
fn languages(ui: &mut Ui, view: &View) {
    let dark = ui.visuals().dark_mode;
    let text_color = ui.visuals().text_color();
    let [_, _, bad] = style::marks(dark);
    let [name, hits, misses, errors, rate] = LANGUAGE_COLUMNS;
    let bar = style::leftover(ui, LANGUAGE_COLUMNS.iter().sum(), 6) - style::ROW_SPACING;
    let heading = |text: &'static str, share: f32, right: bool| {
        style::text_cell(RichText::new(text).small().weak(), share, right, false)
    };
    style::table_row(
        ui,
        vec![
            heading("", name, false),
            heading("Hits", hits, true),
            heading("Misses", misses, true),
            heading("Errors", errors, true),
            heading("Hit rate", rate, true),
            (f32::INFINITY, egui::Align::Min, Box::new(|_ui| {})),
        ],
    );
    for language in &view.languages {
        let language_rate = crate::overtime::hit_rate(language.hits, language.misses);
        let (language_hits, language_misses) = (language.hits, language.misses);
        style::table_row(
            ui,
            vec![
                style::text_cell(RichText::new(&language.name).strong(), name, false, false),
                style::text_cell(RichText::new(fmt::count(language.hits)), hits, true, false),
                style::text_cell(RichText::new(fmt::count(language.misses)), misses, true, false),
                style::text_cell(
                    RichText::new(fmt::count(language.errors))
                        .color(if language.errors > 0 { bad } else { text_color }),
                    errors,
                    true,
                    false,
                ),
                style::text_cell(
                    RichText::new(fmt::percent(language_rate))
                        .color(style::hit_rate_color(language_rate, dark)),
                    rate,
                    true,
                    false,
                ),
                (
                    f32::INFINITY,
                    egui::Align::Min,
                    Box::new(move |ui| style::hit_bar(ui, bar, language_hits, language_misses)),
                ),
            ],
        );
    }
}
