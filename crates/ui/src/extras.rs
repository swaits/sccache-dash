//! Extras: the tables sccache only fills in for some setups.

use eframe::egui::{self, RichText, Ui};
use sccache_dash_api::View;

use crate::style;

pub fn section(ui: &mut Ui, view: &View) {
    if view.extras.is_empty() {
        return;
    }
    style::section(ui, "extras", "Extras", |ui| {
        for (index, extra) in view.extras.iter().enumerate() {
            if index > 0 {
                ui.add_space(6.0);
            }
            ui.label(RichText::new(&extra.title).strong());
            egui::Grid::new(("extra-table", index))
                .num_columns(2)
                .striped(true)
                .spacing([24.0, 4.0])
                .show(ui, |ui| {
                    for (label, value) in &extra.rows {
                        ui.add(egui::Label::new(label).truncate())
                            .on_hover_text(label.clone());
                        ui.add(egui::Label::new(value).wrap());
                    }
                });
        }
    });
}
