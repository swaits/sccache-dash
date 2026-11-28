//! The six stat cards under the headline: all the same size, tops in a line.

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
    let card_width = (width - theme::space::PANEL_GAP * (per_row - 1) as f32) / per_row as f32;
    for line in cards.chunks(per_row) {
        let mut x = left;
        for card in line {
            let change = change(card.count, card.previous, range, card.good_when_up, p);
            style::card(
                ui,
                Rect::from_min_size(Pos2::new(x, top), egui::vec2(card_width, theme::layout::CARD_HEIGHT)),
                card.title,
                &fmt::count(card.count),
                &card.detail,
                change,
                card.color.unwrap_or(p.text),
            );
            x += card_width + theme::space::PANEL_GAP;
        }
        top += theme::layout::CARD_HEIGHT + theme::space::PANEL_GAP;
    }
    ui.add_space(top - ui.cursor().top());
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
