//! Where compiles went: one bar split by outcome, with a legend of counts and
//! shares; what happened inside the built share; and why some could not be
//! cached. How each language fared is its own panel ([`languages`]).

use eframe::egui::{self, Color32, Ui};
use sccache_dash_api::View;

use crate::fmt;
use crate::style::{self, Cell};
use crate::theme;

pub fn section(ui: &mut Ui, view: &View) {
    let totals = &view.totals;
    let p = theme::ui(ui);
    // Five shares of every compiler call; timeouts, cache errors and forced
    // recaches are inside the built share, as sccache counts them.
    let parts: [(&'static str, u64, Color32); 5] = [
        ("From cache", totals.hits, p.from_cache),
        ("Built", totals.misses, p.built),
        ("Not cacheable", totals.not_cacheable, p.not_cacheable),
        ("Unsupported compiler", totals.unsupported_compiler, p.unsupported),
        ("Not a compile", totals.not_compile, p.not_compile),
    ];
    let all: u64 = parts.iter().map(|(_, count, _)| count).sum();
    let percents = fmt::shares(&parts.iter().map(|(_, count, _)| *count).collect::<Vec<_>>());

    style::stacked_bar(ui, &parts, all);
    ui.add_space(6.0);
    let legend: Vec<Vec<Cell>> = parts
        .iter()
        .zip(&percents)
        .map(|((name, count, color), percent)| {
            vec![
                Cell::Marked(*color, theme::body(*name)),
                Cell::Text(theme::number(fmt::count(*count))),
                Cell::Text(theme::number(format!("{percent}%"))),
            ]
        })
        .collect();
    style::table(ui, &[], &legend);

    ui.add_space(theme::space::ITEM);
    ui.add(egui::Label::new(
        theme::small(
            ui,
            format!(
                "Of the built: {} timeouts, {} cache errors, {} forced recaches, {} failed to compile",
                fmt::count(totals.timeouts),
                fmt::count(totals.errors()),
                fmt::count(totals.forced_recaches),
                fmt::count(totals.compile_fails)
            ),
        ),
    ));
}

/// "Why compiles were not cacheable": the reasons table, one row per reason.
pub fn reasons(ui: &mut Ui, view: &View) {
    if view.not_cached.is_empty() {
        ui.label(theme::small(ui, "Every compile could be cached in this range."));
        return;
    }
    let rows: Vec<Vec<Cell>> = view
        .not_cached
        .iter()
        .map(|(reason, count)| {
            vec![
                Cell::Text(theme::body(reason.clone())),
                Cell::Text(theme::number(fmt::count(*count))),
                Cell::Text(theme::number(fmt::share(*count, view.totals.not_cacheable))),
            ]
        })
        .collect();
    style::table(ui, &["Reason", "Compiles", "Share"], &rows);
}

/// How tall "Why compiles were not cacheable" is with `rows` reasons.
pub fn reasons_height(rows: usize) -> f32 {
    let rows = rows.max(1);
    theme::layout::REASONS_FIXED_HEIGHT + rows as f32 * theme::space::ROW
}

/// "By language": one row per language, with hits, misses, errors, the hit rate
/// in its state colour, and a bar of hits against misses.
pub fn languages(ui: &mut Ui, view: &View) {
    if view.languages.is_empty() {
        ui.label(theme::small(ui, "No compiles were counted in this range."));
        return;
    }
    let p = theme::ui(ui);
    // The bar is the first thing to go where the columns are too tight to leave it room.
    let with_bars = ui.available_rect_before_wrap().width() >= theme::layout::LANGUAGE_BARS_FROM;
    let mut head = vec!["", "Hits", "Misses", "Errors", "Hit rate"];
    if with_bars {
        head.push("");
    }
    let mut rows: Vec<Vec<Cell>> = view
        .languages
        .iter()
        .map(|language| {
            let rate = crate::overtime::hit_rate(language.hits, language.misses);
            vec![
                Cell::Text(theme::strong(language.name.clone())),
                Cell::Text(theme::number(fmt::count(language.hits))),
                Cell::Text(theme::number(fmt::count(language.misses))),
                Cell::Text(
                    theme::number(fmt::count(language.errors))
                        .color(if language.errors > 0 { p.bad } else { p.text }),
                ),
                Cell::Text(
                    theme::number(fmt::percent(rate)).color(theme::hit_rate_color(rate, p)),
                ),
            ]
        })
        .collect();
    if with_bars {
        for (row, language) in rows.iter_mut().zip(&view.languages) {
            row.push(Cell::Bar(language.hits, language.misses));
        }
    }
    style::table(ui, &head, &rows);
}
