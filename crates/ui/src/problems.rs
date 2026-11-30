//! Problems: what is wrong, most serious first, as the list under the hero's problem
//! count. Each problem is a line (a square for how serious, its title, a chevron); clicking
//! it shows the full explanation under it, as the reasons list does. The list scrolls inside
//! a fixed height, so a longer list or an open explanation never moves the page.

use eframe::egui::{self, Sense, Ui};
use sccache_dash_api::{Severity, View};

use crate::theme;
use crate::where_went::chevron;

const ROW: f32 = 22.0;
const GAP: f32 = 8.0;
const CHEVRON: f32 = 8.0;

fn open_id(title: &str) -> egui::Id {
    egui::Id::new(("problem-open", title))
}

/// The problems of `view` in a list `height` tall.
pub fn hero_list(ui: &mut Ui, view: &View, height: f32) {
    let p = theme::ui(ui);
    if view.problems.is_empty() {
        ui.add(egui::Label::new(theme::small(ui, "Nothing needs attention.")).truncate());
        return;
    }
    egui::ScrollArea::vertical()
        .id_salt("hero-problems")
        .max_height(height)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let width = ui.available_width();
            let indent = theme::drawing::SEVERITY_DOT + GAP;
            for problem in &view.problems {
                let id = open_id(&problem.title);
                let open = ui.ctx().data(|data| data.get_temp::<bool>(id)).unwrap_or(false);
                let (row, response) = ui.allocate_exact_size(egui::vec2(width, ROW), Sense::click());
                let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, true, problem.title.as_str())
                });
                if response.clicked() {
                    ui.ctx().data_mut(|data| data.insert_temp(id, !open));
                    ui.ctx().request_repaint();
                }
                if response.hovered() {
                    ui.painter().rect_filled(row, theme::space::CONTROL_RADIUS, p.hover);
                }
                let color = match problem.severity {
                    Severity::Error => p.bad,
                    Severity::Warning => p.warn,
                };
                let side = theme::drawing::SEVERITY_DOT;
                ui.painter().rect_filled(
                    egui::Rect::from_center_size(egui::pos2(row.left() + side / 2.0, row.center().y), egui::vec2(side, side)),
                    0.0,
                    color,
                );
                let chevron_x = row.right() - CHEVRON;
                chevron(ui.painter(), egui::pos2(chevron_x + CHEVRON / 2.0, row.center().y), open, p.muted);
                let title = crate::style::galley(ui, theme::body(problem.title.clone()), false, f32::INFINITY);
                let room = (chevron_x - GAP - row.left() - indent).max(10.0);
                let place = egui::Rect::from_min_size(egui::pos2(row.left() + indent, row.top()), egui::vec2(room, ROW));
                ui.painter().with_clip_rect(place).galley(
                    egui::pos2(place.left(), row.center().y - title.size().y / 2.0),
                    title,
                    p.text,
                );
                if open {
                    let detail = crate::style::galley(ui, theme::small(ui, problem.detail.clone()), true, width - indent);
                    let (place, _) = ui.allocate_exact_size(egui::vec2(width, detail.size().y + 6.0), Sense::hover());
                    ui.painter().galley(egui::pos2(place.left() + indent, place.top()), detail, p.muted);
                }
            }
        });
}
