//! Extras: the tables sccache only fills in for some setups.

use eframe::egui::{RichText, Ui};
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
            let label_width = if ui.available_rect_before_wrap().width() < 480.0 {
                104.0
            } else {
                160.0
            };
            for (label, value) in &extra.rows {
                style::table_row(
                    ui,
                    vec![
                        style::text_cell(RichText::new(label.as_str()).strong(), label_width, false, false),
                        style::text_cell(RichText::new(value.as_str()), f32::INFINITY, false, true),
                    ],
                );
            }
        }
    });
}
