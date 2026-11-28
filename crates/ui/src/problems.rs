//! Problems: what is wrong, most serious first. A dot for how serious, the
//! title, and the detail in small print.

use eframe::egui::{self, Ui};
use sccache_dash_api::{Severity, View};

use crate::style;
use crate::theme;

pub fn section(ui: &mut Ui, view: &View) {
    let p = theme::ui(ui);
    if view.problems.is_empty() {
        // Nothing to alarm: a calm dot in the good colour and the words.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::space::ITEM + 2.0;
            style::dot(ui, p.good);
            ui.label(theme::body("No problems"));
        });
        ui.add(egui::Label::new(theme::small(ui, "Nothing needs attention.")).wrap());
        return;
    }
    for (index, problem) in view.problems.iter().enumerate() {
        if index > 0 {
            ui.add_space(theme::space::BETWEEN_PARTS);
        }
        let color = match problem.severity {
            Severity::Error => p.bad,
            Severity::Warning => p.warn,
        };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::space::ITEM + 2.0;
            style::dot(ui, color);
            ui.add(
                egui::Label::new(
                    theme::strong(problem.title.clone()).color(color),
                ),
            );
        });
        ui.add(egui::Label::new(theme::small(ui, problem.detail.clone())).wrap());
    }
}
