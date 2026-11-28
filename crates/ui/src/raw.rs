//! Raw counters: the sccache stats exactly as the server read them, as compact
//! key/value lines that flow in columns. The panel opens and closes; it starts
//! open.

use std::cell::Cell;

use eframe::egui::{self, Pos2, Rect, Sense, Ui};
use sccache_dash_api::View;

use crate::style;
use crate::theme;

/// Every leaf of the JSON as its dotted path and its value as text.
fn leaves(value: &serde_json::Value, path: String, out: &mut Vec<(String, String)>) {
    match value {
        serde_json::Value::Object(fields) => {
            for (name, value) in fields {
                let path = if path.is_empty() { name.clone() } else { format!("{path}.{name}") };
                leaves(value, path, out);
            }
        }
        serde_json::Value::Array(items) => {
            for (index, value) in items.iter().enumerate() {
                leaves(value, format!("{path}[{index}]"), out);
            }
        }
        leaf => out.push((
            path,
            match leaf {
                serde_json::Value::String(text) => text.clone(),
                serde_json::Value::Null => "null".to_owned(),
                number => number.to_string(),
            },
        )),
    }
}

/// How many columns of key/value lines fit in a panel's `inner` width.
fn columns(inner: f32) -> usize {
    let gap = theme::space::PANEL_GAP + 4.0;
    (((inner + gap) / (theme::layout::RAW_LINE_WIDTH + gap)) as usize).clamp(1, 3)
}

/// How tall the panel is when it is `width` wide: its title and, when open,
/// its lines.
pub fn height(view: &View, width: f32, open: bool) -> f32 {
    let title = theme::space::ROW + theme::space::UNDER_TITLE + 2.0 * (theme::space::PANEL_PADDING + 1.0);
    if !open {
        return title - theme::space::UNDER_TITLE + theme::space::LINE;
    }
    let mut lines = 0;
    if !view.raw.is_null() {
        let mut out = Vec::new();
        leaves(&view.raw, String::new(), &mut out);
        lines = out.len();
    }
    let inner = width - 2.0 * (theme::space::PANEL_PADDING + 1.0);
    title + lines.div_ceil(columns(inner)) as f32 * theme::space::ROW
}

/// The panel at `rect`; its title opens and closes it. Returns the rect it took.
pub fn section(ui: &mut Ui, view: &View, rect: Rect) -> Rect {
    let id = egui::Id::unique("raw-counters-open");
    let open = Cell::new(ui.ctx().data_mut(|data| data.get_temp::<bool>(id)).unwrap_or(true));
    let (_, taken) = style::panel_titled(
        ui,
        rect,
        |ui| {
            let mut now = open.get();
            style::toggling_title(ui, "Raw counters", &mut now);
            open.set(now);
        },
        |ui| {
            let open = open.get();
            ui.ctx().data_mut(|data| data.insert_temp(id, open));
            if !open {
                return;
            }
            match &view.raw {
                serde_json::Value::Null => {
                    ui.label(theme::body("sccache's raw counters could not be read."));
                }
                value => {
                    let mut lines = Vec::new();
                    leaves(value, String::new(), &mut lines);
                    flow(ui, &lines);
                }
            }
        },
    );
    taken
}

/// Key/value lines in as many columns of the raw line width as fit, filled
/// left to right and then down: each line in its own cell, the key in small
/// print and the value in mono right after it.
fn flow(ui: &mut Ui, lines: &[(String, String)]) {
    let p = theme::ui(ui);
    let width = ui.available_rect_before_wrap().width();
    let gap = theme::space::PANEL_GAP + 4.0;
    let columns = columns(width);
    let cell = (width - gap * (columns - 1) as f32) / columns as f32;
    let font = egui::FontId::proportional(theme::px::SMALL);
    let mono = theme::number_font(theme::px::SMALL);
    for line in lines.chunks(columns) {
        // One exact row of cells: a row is laid out, never wrapped, so every column is used.
        ui.allocate_ui_with_layout(
            egui::vec2(width, theme::space::ROW),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (key, value) in line {
                    let (rect, response) =
                        ui.allocate_exact_size(egui::vec2(cell, theme::space::ROW), Sense::hover());
                    let painter = ui.painter();
                    let clip = rect.intersect(ui.clip_rect());
                    let value_galley = painter.layout_no_wrap(value.clone(), mono.clone(), p.text);
                    let value_width = value_galley.size().x;
                    // The value follows its key by the key/value gap, not pushed to the cell's edge;
                    // where the two do not fit, the key ends in "…" and all of it shows on hover.
                    let key_room = (rect.width() - theme::space::KEY_VALUE_GAP - value_width).max(0.0);
                    let key_galley = painter.layout_no_wrap(key.clone(), font.clone(), p.muted);
                    let key_width = key_galley.size().x;
                    let cut = key_width > key_room;
                    let key_galley = if cut {
                        let mut chars = key.chars().count();
                        loop {
                            chars -= 1;
                            let shorter: String = key.chars().take(chars).collect::<String>() + "…";
                            let galley = painter.layout_no_wrap(shorter, font.clone(), p.muted);
                            if galley.size().x <= key_room || chars <= 1 {
                                break galley;
                            }
                        }
                    } else {
                        key_galley
                    };
                    let key_width = key_galley.size().x;
                    painter.with_clip_rect(clip).galley(
                        Pos2::new(rect.left(), rect.center().y - key_galley.size().y / 2.0),
                        key_galley,
                        p.muted,
                    );
                    let value_left = rect.left() + key_width + theme::space::KEY_VALUE_GAP;
                    painter.with_clip_rect(clip).galley(
                        Pos2::new(value_left, rect.center().y - value_galley.size().y / 2.0),
                        value_galley,
                        p.text,
                    );
                    if cut || value_left + value_width > rect.right() {
                        response.on_hover_text(format!("{key}  {value}"));
                    }
                }
            },
        );
    }
}
