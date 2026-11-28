//! The six compact cards under the headline.

use eframe::egui::{self, Color32, RichText, Ui};
use sccache_dash_api::{Range, View};

use crate::fmt;
use crate::style;

/// Every card is this tall, whatever it has to say.
const HEIGHT: f32 = 78.0;

pub fn row(ui: &mut Ui, view: &View, dark: bool) {
    let totals = &view.totals;
    let previous = view.previous.as_ref();
    let range = view.range.unwrap_or(Range::Day);
    let [good, _, bad] = style::marks(dark);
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
            color: (totals.timeouts > 0).then_some(bad),
            detail: String::new(),
            previous: previous.map(|previous| previous.timeouts),
            good_when_up: false,
        },
        Card {
            title: "Cache errors",
            count: cache_errors,
            color: (cache_errors > 0).then_some(bad),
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

    let width = ui.available_rect_before_wrap().width();
    let spacing = ui.spacing().item_spacing.x;
    // Three across where there is room, two on a phone.
    let per_row = if width >= 700.0 { 3.0 } else { 2.0 };
    let card_width = (width - spacing * (per_row - 1.0)) / per_row;
    ui.horizontal_wrapped(|ui| {
        for card in cards {
            card.draw(ui, card_width, range, [good, bad]);
        }
    });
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

impl Card {
    fn draw(self, ui: &mut Ui, width: f32, range: Range, [good, bad]: [Color32; 2]) {
        let margin = 8.0;
        // Laid out from the top down inside exactly `width`, whatever row it sits in.
        ui.allocate_ui_with_layout(egui::vec2(width, HEIGHT), egui::Layout::top_down(egui::Align::Min), |ui| {
        egui::Frame::group(ui.style())
            .inner_margin(margin)
            .show(ui, |ui| {
                ui.set_width(ui.available_rect_before_wrap().width() - 2.0);
                ui.set_min_height(HEIGHT - 2.0 * margin);
                ui.add(egui::Label::new(RichText::new(self.title).small()).truncate());
                let color = self.color.unwrap_or_else(|| ui.visuals().text_color());
                ui.add(egui::Label::new(RichText::new(fmt::count(self.count)).size(20.0).color(color)).truncate());
                let detail = ui.add(
                    egui::Label::new(RichText::new(&self.detail).small().weak()).truncate(),
                );
                if !self.detail.is_empty() {
                    detail.on_hover_text(self.detail.clone());
                }
                let (change, color) = change(self.count, self.previous, range, self.good_when_up, [good, bad]);
                ui.add(egui::Label::new(RichText::new(change).small().color(color)).truncate());
            });
        });
    }
}

/// How a count compares with the period before, and the colour that change deserves.
fn change(
    count: u64,
    previous: Option<u64>,
    range: Range,
    good_when_up: bool,
    [good, bad]: [Color32; 2],
) -> (String, Color32) {
    let gray = Color32::GRAY;
    let Some(previous) = previous else {
        return (String::new(), gray);
    };
    if previous == 0 {
        return (if count == 0 { String::new() } else { "was 0 before".into() }, gray);
    }
    let change = (count as f64 - previous as f64) / previous as f64 * 100.0;
    if change.abs() < 0.5 {
        return ("no change".into(), gray);
    }
    let better = (change > 0.0) == good_when_up;
    (
        format!("{change:+.0}% vs {}", fmt::previous_label(range)),
        if better { good } else { bad },
    )
}
