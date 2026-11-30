//! The six counters under the headline: one quiet strip, all cells the same size, tops in a line.

use eframe::egui::{self, Color32, Pos2, Rect, RichText};

use sccache_dash_api::{Range, View};

use crate::fmt;
use crate::style;
use crate::theme;

/// The cards in `per_row` per row: six in one row on a wide screen, three in
/// the two-column layout, two on a phone.
pub fn row(ui: &mut egui::Ui, view: &View, per_row: usize) {
    let totals = &view.totals;
    let previous = view.previous.as_ref();
    let range = view.range.unwrap_or(Range::Day);
    let p = theme::ui(ui);
    let requests = totals.requests;
    let cache_errors = totals.errors();
    let cards = [
        Card {
            title: "Cache hits",
            count: totals.hits,
            color: None,
            detail: format!("{} of compiler calls", fmt::share(totals.hits, requests)),
            previous: previous.map(|previous| previous.hits),
            good_when_up: true,
        },
        Card {
            title: "Cache misses",
            count: totals.misses,
            color: None,
            detail: format!("{} of compiler calls", fmt::share(totals.misses, requests)),
            previous: previous.map(|previous| previous.misses),
            good_when_up: false,
        },
        Card {
            title: "Timeouts",
            count: totals.timeouts,
            color: (totals.timeouts > 0).then_some(p.bad),
            detail: String::new(),
            previous: previous.map(|previous| previous.timeouts),
            good_when_up: false,
        },
        Card {
            title: "Cache errors",
            count: cache_errors,
            color: (cache_errors > 0).then_some(p.bad),
            detail: format!(
                "{} read · {} write · {} other",
                fmt::count(totals.read_errors),
                fmt::count(totals.write_errors),
                fmt::count(totals.other_errors)
            ),
            previous: previous.map(|previous| previous.errors()),
            good_when_up: false,
        },
        Card {
            title: "Compile failures",
            count: totals.compile_fails,
            color: None,
            detail: String::new(),
            previous: previous.map(|previous| previous.compile_fails),
            good_when_up: false,
        },
        Card {
            title: "Forced recaches",
            count: totals.forced_recaches,
            color: None,
            detail: String::new(),
            previous: previous.map(|previous| previous.forced_recaches),
            good_when_up: false,
        },
    ];

    let per_row = per_row.max(1);
    let left = ui.cursor().left();
    let mut top = ui.cursor().top();
    let width = ui.available_rect_before_wrap().width();
    let cell_width = width / per_row as f32;
    let height = theme::layout::STRIP_ROW_HEIGHT;
    let rule = egui::Stroke::new(1.0, p.border);
    ui.painter().hline(left..=left + width, top + 0.5, rule);
    for (line_index, line) in cards.chunks(per_row).enumerate() {
        if line_index > 0 {
            ui.painter().hline(left..=left + width, top + 0.5, egui::Stroke::new(1.0, p.grid));
        }
        for (index, card) in line.iter().enumerate() {
            let change = change(card.count, card.previous, range, card.good_when_up, p);
            style::card(
                ui,
                Rect::from_min_size(Pos2::new(left + index as f32 * cell_width, top), egui::vec2(cell_width, height)),
                index == 0,
                card.title,
                &fmt::count(card.count),
                &card.detail,
                change,
                card.color.unwrap_or(p.text),
            );
        }
        top += height;
    }
    ui.painter().hline(left..=left + width, top - 0.5, rule);
    ui.add_space(top - ui.cursor().top());
    ui.add_space(theme::space::PANEL_GAP);
}

struct Card {
    title: &'static str,
    count: u64,
    /// The colour of the count when it is worth a look.
    color: Option<Color32>,
    /// The line between the count and the comparison.
    detail: String,
    /// The same count in the period before, when the server has one.
    previous: Option<u64>,
    /// Whether more of this count is good news.
    good_when_up: bool,
}

/// How a count compares with the period before, and the colour that change deserves.
fn change(count: u64, previous: Option<u64>, range: Range, good_when_up: bool, p: &theme::Palette) -> RichText {
    let Some(previous) = previous else {
        return RichText::new("").font(egui::FontId::proportional(theme::px::SMALL));
    };
    if previous == 0 {
        return small_plain(p, if count == 0 { String::new() } else { "was 0 before".into() });
    }
    let change = (count as f64 - previous as f64) / previous as f64 * 100.0;
    if change.abs() < 0.5 {
        return small_plain(p, "no change".into());
    }
    let better = (change > 0.0) == good_when_up;
    RichText::new(format!("{change:+.0}% vs {}", fmt::previous_label(range)))
        .font(egui::FontId::proportional(theme::px::SMALL))
        .color(if better { p.good } else { p.bad })
}

fn small_plain(p: &theme::Palette, text: String) -> RichText {
    RichText::new(text)
        .font(egui::FontId::proportional(theme::px::SMALL))
        .color(p.muted)
}
