//! Extras: the tables sccache only fills in for some setups, one panel each.

use sccache_dash_api::View;

use crate::style::{self, Cell};
use crate::theme;

pub fn section(ui: &mut eframe::egui::Ui, view: &View) {
    for extra in &view.extras {
        let rows: Vec<Vec<Cell>> = extra
            .rows
            .iter()
            .map(|(label, value)| {
                vec![
                    Cell::Text(theme::strong(label.clone())),
                    Cell::Text(theme::number(value.clone())),
                ]
            })
            .collect();
        style::table(ui, &[], &rows);
    }
}
