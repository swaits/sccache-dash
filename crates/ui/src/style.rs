//! Drawings shared by the panels: the grid, panels, cards, tables, bars and
//! chart keys. Every colour and size comes from [`crate::theme`].

use std::sync::Arc;

use eframe::egui::{self, Align, Align2, Color32, Galley, Layout, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind, Ui};
use egui::TextWrapMode;

use crate::theme::{self, px, space};

/// The palette of the theme being drawn.
pub fn p(ui: &Ui) -> &'static theme::Palette {
    theme::ui(ui)
}

/// The width of `text` in `font`.
pub fn text_width(ui: &Ui, text: &str, font: egui::FontId) -> f32 {
    ui.painter()
        .layout_no_wrap(text.to_owned(), font, theme::ui(ui).text)
        .size()
        .x
}

/// Lay `text` out: on one line, or wrapped at `width` when `wrap` is set.
pub fn galley(ui: &Ui, text: RichText, wrap: bool, width: f32) -> Arc<Galley> {
    egui::WidgetText::from(text).into_galley(
        ui,
        Some(if wrap { TextWrapMode::Wrap } else { TextWrapMode::Extend }),
        width,
        egui::FontSelection::Default,
    )
}

/// A colour made see-through.
pub fn tint(color: Color32, share: f32) -> Color32 {
    theme::tint(color, share)
}

// ---- The grid ----

/// How wide a panel is that spans `span` of the `columns` columns of a row.
pub fn span_width(ui: &Ui, columns: usize, span: usize) -> f32 {
    let all = ui.available_rect_before_wrap().width();
    span_of(all, columns, span)
}

/// The same, from the row's width instead of a `Ui`.
pub fn span_of(row_width: f32, columns: usize, span: usize) -> f32 {
    let gaps = space::PANEL_GAP;
    let one = (row_width - gaps * (columns as f32 - 1.0)) / columns as f32;
    one * span as f32 + gaps * (span as f32 - 1.0)
}

/// Where the panels of a row go: one rectangle per entry of `spans` (each the
/// number of columns the panel spans), all `height` tall, starting at the
/// cursor. Nothing is allocated yet; [`end_row`] does that.
pub fn cells(ui: &Ui, height: f32, spans: &[usize]) -> Vec<Rect> {
    let columns: usize = spans.iter().sum();
    let top_left = ui.cursor().min;
    let mut left = top_left.x;
    spans
        .iter()
        .map(|span| {
            let width = span_width(ui, columns, *span);
            let rect = Rect::from_min_size(Pos2::new(left, top_left.y), egui::vec2(width, height));
            left += width + space::PANEL_GAP;
            rect
        })
        .collect()
}

/// Close a row of panels drawn at `rects`: the cursor moves below the tallest.
pub fn end_row(ui: &mut Ui, rects: &[Rect]) {
    let bottom = rects.iter().map(|rect| rect.bottom()).fold(0.0, f32::max);
    let left = rects.first().map_or(ui.cursor().left(), |rect| rect.left());
    ui.allocate_rect(
        Rect::from_min_max(Pos2::new(left, ui.cursor().top()), Pos2::new(ui.cursor().right(), bottom)),
        Sense::hover(),
    );
    ui.add_space(space::PANEL_GAP);
}

/// A hairline across the panel at the cursor.
pub fn rule(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_rect_before_wrap().width(), 1.0),
        Sense::hover(),
    );
    ui.painter()
        .hline(rect.x_range(), rect.top() + 0.5, Stroke::new(1.0, p(ui).border));
}

// ---- Panels and cards ----

/// A panel with a title, at `rect`: panel colour, a 1 px border, 8 px corners.
/// It comes out at least as tall as `rect`; the rect it took is returned second.
pub fn panel<R>(ui: &mut Ui, rect: Rect, title: &str, body: impl FnOnce(&mut Ui) -> R) -> (R, Rect) {
    let text = theme::title(ui, title).text().to_owned();
    panel_titled(
        ui,
        rect,
        |ui| {
            ui.add(egui::Label::new(theme::title(ui, text)).truncate());
        },
        body,
    )
}

/// [`panel`] with the title drawn by `title`: one line, `UNDER_TITLE` under it.
pub fn panel_titled<R>(
    ui: &mut Ui,
    rect: Rect,
    title: impl FnOnce(&mut Ui),
    body: impl FnOnce(&mut Ui) -> R,
) -> (R, Rect) {
    let p = p(ui);
    let pad = space::PANEL_PADDING + 1.0;
    let mut inner = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink(pad))
            .layout(Layout::top_down(Align::Min)),
    );
    inner.set_width((rect.width() - 2.0 * pad).max(0.0));
    inner.set_min_height((rect.height() - 2.0 * pad).max(0.0));
    inner.spacing_mut().item_spacing = egui::vec2(space::ITEM, space::LINE);
    // A placeholder goes under the content now and is filled with the panel once
    // its height is known, so a body that needs more room still sits on it.
    let background = ui.painter().add(Shape::Noop);
    title(&mut inner);
    inner.add_space(space::UNDER_TITLE);
    let value = body(&mut inner);
    let taken = inner.min_rect().expand(pad);
    ui.painter().set(
        background,
        Shape::Vec(vec![
            Shape::rect_filled(taken, space::PANEL_RADIUS, p.panel),
            Shape::rect_stroke(taken, space::PANEL_RADIUS, Stroke::new(1.0, p.border), StrokeKind::Inside),
        ]),
    );
    (value, taken)
}

/// A message that must be noticed: the bad colour as a tint and a border, on
/// the panel colour.
pub fn banner(ui: &mut Ui, text: RichText, color: Color32) {
    let p = p(ui);
    let width = ui.available_rect_before_wrap().width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 40.0), Sense::hover());
    ui.painter().rect(
        rect,
        space::CONTROL_RADIUS,
        tint(color, 0.14),
        Stroke::new(1.0, tint(color, 0.5)),
        StrokeKind::Inside,
    );
    let galley = galley(
        ui,
        text.strong().font(theme::semibold(px::BODY)),
        true,
        width - 2.0 * space::PANEL_PADDING,
    );
    ui.painter().galley(
        Pos2::new(rect.left() + space::PANEL_PADDING, rect.center().y - galley.size().y / 2.0),
        galley,
        p.text,
    );
}

/// The title of a panel that opens and closes when clicked. `open` is read and
/// written through `toggle`; returns whether it is open after the click.
pub fn toggling_title(ui: &mut Ui, title: &str, open: &mut bool) -> bool {
    let p = p(ui);
    let width = ui.available_rect_before_wrap().width();
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, space::ROW), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
    if response.clicked() {
        *open = !*open;
    }
    let painter = ui.painter();
    let color = if response.hovered() { p.text } else { p.muted };
    let galley = galley(ui, theme::title(ui, title).color(color), false, f32::INFINITY);
    painter.galley(
        Pos2::new(rect.left(), rect.center().y - galley.size().y / 2.0),
        galley,
        color,
    );
    // A small chevron at the right: down when open, right when closed.
    let at = Pos2::new(rect.right() - 4.0, rect.center().y);
    let stroke = Stroke::new(1.5, p.muted);
    let points = if *open {
        vec![
            Pos2::new(at.x - 4.0, at.y - 2.0),
            at,
            Pos2::new(at.x + 4.0, at.y - 2.0),
        ]
    } else {
        vec![
            Pos2::new(at.x - 2.0, at.y - 4.0),
            at,
            Pos2::new(at.x - 2.0, at.y + 4.0),
        ]
    };
    painter.add(Shape::line(points, stroke));
    *open
}

/// One stat card: a small upper-case label, the number in mono, one line of
/// small print and the change against the period before. Exactly `rect`.
pub fn card(ui: &mut Ui, rect: Rect, label: &str, number: &str, detail: &str, change: RichText, color: Color32) {
    let p = p(ui);
    ui.allocate_rect(rect, Sense::hover());
    let painter = ui.painter();
    painter.rect(
        rect,
        space::PANEL_RADIUS,
        p.panel,
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
    let mut inner = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink(space::CARD_PADDING + 1.0))
            .layout(Layout::top_down(Align::Min)),
    );
    inner.set_width(rect.width() - 2.0 * (space::CARD_PADDING + 1.0));
    inner.spacing_mut().item_spacing = egui::vec2(space::ITEM, 1.0);
    inner.add(egui::Label::new(theme::title(ui, label)).truncate());
    inner.add(
        egui::Label::new(
            RichText::new(number)
                .font(theme::number_font(px::CARD_NUMBER))
                .color(color),
        )
        .truncate(),
    );
    let detail_label = inner.add(egui::Label::new(theme::small(ui, detail)).truncate());
    if !detail.is_empty() {
        detail_label.on_hover_text(detail);
    }
    inner.add(egui::Label::new(change).truncate());
}

// ---- Controls ----

/// One segmented control: `labels` side by side in one pill, the `chosen` one
/// marked with the accent. Returns the segment that was clicked.
pub fn segmented(ui: &mut Ui, id_salt: &'static str, labels: &[&str], chosen: usize) -> Option<usize> {
    let p = p(ui);
    let font = theme::medium(px::BODY);
    let widths: Vec<f32> = labels
        .iter()
        .map(|label| text_width(ui, label, font.clone()) + 2.0 * space::CONTROL_PAD)
        .collect();
    let total: f32 = widths.iter().sum();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(total, space::CONTROL_HEIGHT), Sense::hover());
    let painter = ui.painter();
    painter.rect(
        rect,
        space::CONTROL_RADIUS,
        p.track,
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
    let mut left = rect.left();
    let mut clicked = None;
    for (index, (label, width)) in labels.iter().zip(&widths).enumerate() {
        let segment = Rect::from_min_max(Pos2::new(left, rect.top()), Pos2::new(left + width, rect.bottom()));
        let response = ui
            .interact(segment, ui.scope_id().with(id_salt).with(index), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let selected = index == chosen;
        let fill = if selected {
            tint(p.accent, 0.22)
        } else if response.hovered() {
            p.hover
        } else {
            Color32::TRANSPARENT
        };
        if selected || response.hovered() {
            painter.rect_filled(segment.shrink2(egui::vec2(1.0, 1.0)), space::CONTROL_RADIUS - 2.0, fill);
        }
        if index > 0 && !selected && index - 1 != chosen {
            painter.vline(segment.left() + 0.5, segment.y_range().shrink(7.0), Stroke::new(1.0, p.border));
        }
        let color = if selected {
            p.accent
        } else if response.hovered() {
            p.text
        } else {
            p.muted
        };
        painter.text(segment.center(), Align2::CENTER_CENTER, *label, font.clone(), color);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, selected, *label));
        if response.clicked() {
            clicked = Some(index);
        }
        left += width;
    }
    clicked
}

// ---- Tables ----

/// What one cell of a [`table`] holds.
pub enum Cell {
    Text(RichText),
    /// A colour square, then text: the entry of a legend.
    Marked(Color32, RichText),
    /// A hit-rate bar for `hits` out of `hits + misses`; its column is fixed width.
    Bar(u64, u64),
}

/// A table that lives inside its panel: columns as wide as what they hold, the
/// first column taking the slack; numbers in mono, right-aligned when the head
/// is; rows 24 px, a hairline between them; the head in the panel-title style.
/// A cell whose text does not fit is cut, and shows all of it on hover.
pub fn table(ui: &mut Ui, head: &[&str], rows: &[Vec<Cell>]) {
    let p = p(ui);
    let width = ui.available_rect_before_wrap().width();
    let columns = head.len().max(rows.first().map_or(0, |row| row.len()));
    let pad = space::CELL_PAD;
    let title_font = theme::title_font();
    let mut natural: Vec<f32> = head
        .iter()
        .map(|text| {
            text_width(ui, &text.to_uppercase(), title_font.clone()) + 2.0 * pad
                + text.chars().count() as f32 * space::TITLE_SPACING
        })
        .collect();
    natural.resize(columns, 0.0);
    let mut galleys: Vec<Vec<(Option<Arc<Galley>>, String)>> = Vec::with_capacity(rows.len());
    for row in rows {
        let mut line = Vec::with_capacity(columns);
        for (column, cell) in row.iter().enumerate() {
            match cell {
                Cell::Marked(_, text) | Cell::Text(text) => {
                    let galley = galley(ui, text.clone(), false, f32::INFINITY);
                    let mark = if matches!(cell, Cell::Marked(..)) {
                        theme::drawing::LEGEND_SWATCH + 6.0
                    } else {
                        0.0
                    };
                    natural[column] = natural[column].max(galley.size().x + 2.0 * pad + mark);
                    line.push((Some(galley), text.text().to_owned()));
                }
                Cell::Bar(..) => {
                    natural[column] = natural[column].max(theme::drawing::HIT_BAR + 2.0 * pad);
                    line.push((None, String::new()));
                }
            }
        }
        galleys.push(line);
    }
    // The label column takes the slack, and gives first when the table is too
    // wide (after a bar column, which can shrink to a stub).
    let whole: f32 = natural.iter().sum();
    let slack = width - whole;
    if slack >= 0.0 {
        natural[0] += slack;
    } else {
        let bar = rows.first().and_then(|row| {
            row.iter().position(|cell| matches!(cell, Cell::Bar(..)))
        });
        let mut missing = -slack;
        if let Some(bar) = bar {
            let give = missing.min((natural[bar] - 28.0).max(0.0));
            natural[bar] -= give;
            missing -= give;
        }
        let give = missing.min((natural[0] - 2.0 * pad - space::LABEL_MIN).max(0.0));
        natural[0] -= give;
        missing -= give;
        if missing > 0.0 && whole > 0.0 {
            for size in &mut natural {
                *size -= missing * *size / whole;
            }
        }
    }
    let lefts: Vec<f32> = natural
        .iter()
        .scan(ui.cursor().left(), |left, size| {
            let at = *left;
            *left += size;
            Some(at)
        })
        .collect();

    let height = space::ROW * (rows.len() + usize::from(!head.is_empty())) as f32;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), Sense::hover());
    let painter = ui.painter().with_clip_rect(rect);
    let cell_rect = |column: usize, top: f32| {
        Rect::from_min_max(
            Pos2::new(lefts[column], top),
            Pos2::new(lefts[column] + natural[column], top + space::ROW),
        )
    };
    let put = |ui: &mut Ui, place: Rect, galley: &Arc<Galley>, text: &str, right: bool, id: egui::Id| {
        let fits = galley.size().x + 2.0 * pad <= place.width() + 0.5;
        let x = if right { place.right() - pad - galley.size().x } else { place.left() + pad };
        let pos = Pos2::new(x, place.center().y - galley.size().y / 2.0);
        let clip = place.intersect(ui.clip_rect());
        ui.painter().with_clip_rect(clip).galley(pos, galley.clone(), p.text);
        if !fits {
            ui.interact(place, id, Sense::hover()).on_hover_text(text.to_owned());
        }
    };

    let mut top = rect.top();
    if !head.is_empty() {
        for (column, text) in head.iter().enumerate() {
            let place = cell_rect(column, top);
            if text.is_empty() {
                continue;
            }
            let galley = ui.painter().layout_no_wrap(text.to_uppercase(), title_font.clone(), p.muted);
            put(ui, place, &galley, text, column > 0, ui.scope_id().with(("head", column)));
        }
        painter.hline(rect.x_range(), top.round() + space::ROW + 0.5, Stroke::new(1.0, p.border));
        top += space::ROW;
    }

    // Without a head the rows start at the top; with one, under it.
    let first = top + if head.is_empty() { 0.0 } else { space::ROW };
    for (index, (row, line)) in rows.iter().zip(&galleys).enumerate() {
        top = first + index as f32 * space::ROW;
        if index + 1 < rows.len() {
            painter.hline(rect.x_range(), top.round() + space::ROW + 0.5, Stroke::new(1.0, p.grid));
        }
        for (column, cell) in row.iter().enumerate() {
            let place = cell_rect(column, top);
            match cell {
                Cell::Text(_) => {
                    let (galley, text) = &line[column];
                    if let Some(galley) = galley {
                        put(ui, place, galley, text, column > 0, ui.scope_id().with(("cell", index, column)));
                    }
                }
                Cell::Marked(color, _) => {
                    let side = theme::drawing::LEGEND_SWATCH;
                    let square = Rect::from_center_size(
                        Pos2::new(place.left() + pad + side / 2.0, place.center().y),
                        egui::vec2(side, side),
                    );
                    ui.painter().rect_filled(square, 2.0, *color);
                    let (galley, text) = &line[column];
                    if let Some(galley) = galley {
                        let text_place = Rect::from_min_max(
                            Pos2::new(place.left() + pad + side + 6.0, place.top()),
                            place.max,
                        );
                        put(ui, text_place, galley, text, false, ui.scope_id().with(("cell", index, column)));
                    }
                }
                Cell::Bar(hits, misses) => {
                    // As wide as its column, which shrinks before the text does.
                    let bar = Rect::from_min_size(
                        Pos2::new(place.left() + pad, place.center().y - theme::drawing::HIT_BAR_HEIGHT / 2.0),
                        egui::vec2((place.width() - 2.0 * pad).max(0.0), theme::drawing::HIT_BAR_HEIGHT),
                    );
                    hit_bar(ui, bar, *hits, *misses);
                }
            }
        }
    }
}


/// A bar filled from the left to `fraction` of its width (0 to 1), always `height` tall.
pub fn meter(ui: &mut Ui, height: f32, fraction: f64, fill: Color32) {
    let width = ui.available_rect_before_wrap().width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), Sense::hover());
    fill_bar(ui, rect, fraction, fill);
}

/// The same, in a rectangle already chosen.
pub fn fill_bar(ui: &mut Ui, rect: Rect, fraction: f64, fill: Color32) {
    let p = p(ui);
    let painter = ui.painter();
    painter.rect_filled(rect, rect.height() / 2.0, p.track);
    let width = rect.width() * fraction.clamp(0.0, 1.0) as f32;
    if width > 0.5 {
        painter.rect_filled(
            Rect::from_min_max(rect.min, Pos2::new(rect.left() + width, rect.bottom())),
            rect.height() / 2.0,
            fill,
        );
    }
}

/// One bar split into coloured parts. The parts fill the whole width when
/// their counts add up to `total`; a part with no count gets no width. What
/// each part holds shows on hover.
pub fn stacked_bar(ui: &mut Ui, parts: &[(&'static str, u64, Color32)], total: u64) {
    let p = p(ui);
    let width = ui.available_rect_before_wrap().width();
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(width, theme::drawing::STACKED_BAR),
        Sense::hover(),
    );
    let painter = ui.painter();
    painter.rect_filled(rect, 3.0, p.track);
    let mut x = rect.left();
    let mut tip = String::new();
    for (name, part, color) in parts {
        let width = if total > 0 { rect.width() * *part as f64 as f32 / total as f32 } else { 0.0 };
        if width > 0.0 {
            let part_rect = Rect::from_min_max(Pos2::new(x, rect.top()), Pos2::new(x + width, rect.bottom()));
            painter.rect_filled(part_rect, 3.0, *color);
            x += width;
            tip.push_str(&format!(
                "{name}: {} ({})\n",
                crate::fmt::count(*part),
                crate::fmt::share(*part, total)
            ));
        }
    }
    if !tip.is_empty() {
        response.on_hover_text(tip.trim_end());
    }
}

/// A short bar showing hits (in the "from cache" colour) against misses.
pub fn hit_bar(ui: &mut Ui, rect: Rect, hits: u64, misses: u64) {
    let p = p(ui);
    let painter = ui.painter();
    painter.rect_filled(rect, rect.height() / 2.0, p.track);
    let total = hits + misses;
    if total > 0 {
        let hit_width = rect.width() * hits as f32 / total as f32;
        painter.rect_filled(
            Rect::from_min_max(rect.min, Pos2::new(rect.left() + hit_width, rect.bottom())),
            rect.height() / 2.0,
            p.from_cache,
        );
    }
}

pub fn dot(ui: &mut Ui, color: Color32) {
    let side = theme::drawing::SEVERITY_DOT;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(side, side), Sense::hover());
    ui.painter().circle_filled(rect.center(), side / 2.0, color);
}

/// A trend line one point per bucket, drawn in a strip `height` tall. `None`
/// points break the line, so a gap never looks like a zero. `top` is the value
/// drawn at the top of the strip.
pub fn sparkline(ui: &mut Ui, height: f32, values: &[Option<f64>], top: f64, color: Color32) {
    let p = p(ui);
    let width = ui.available_rect_before_wrap().width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), Sense::hover());
    let painter = ui.painter();
    painter.hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, p.grid));
    if values.is_empty() || top <= 0.0 {
        return;
    }
    let at = |index: usize, value: f64| {
        Pos2::new(
            rect.left() + rect.width() * ((index as f32 + 0.5) / values.len() as f32),
            rect.bottom() - (rect.height() * (value / top) as f32).min(rect.height()),
        )
    };
    let mut run: Vec<Pos2> = Vec::new();
    let flush = |run: &mut Vec<Pos2>, painter: &egui::Painter| match run.len() {
        0 => {}
        1 => {
            painter.circle_filled(run[0], 2.0, color);
            run.clear();
        }
        _ => {
            painter.add(Shape::line(std::mem::take(run), Stroke::new(1.5, color)));
        }
    };
    for (index, value) in values.iter().enumerate() {
        match value {
            Some(value) => run.push(at(index, *value)),
            None => flush(&mut run, painter),
        }
    }
    flush(&mut run, painter);
}

/// Where a value between a tenth of a millisecond and 100 seconds sits on a
/// scale that lets 0.7 ms and 8 s both be seen.
pub fn log_fraction(ms: f64) -> f64 {
    const LOW: f64 = -1.0;
    const HIGH: f64 = 5.0;
    if !ms.is_finite() || ms <= 0.0 {
        return 0.0;
    }
    let position = (ms.log10() - LOW) / (HIGH - LOW);
    position.clamp(0.02, 1.0)
}

// ---- Chart keys ----

/// What an entry of a chart's key stands for.
pub enum Mark {
    /// A bar.
    Fill(Color32),
    /// A line.
    Line(Color32),
    /// A dashed line: a reset.
    Dashed(Color32),
    /// Time nothing was recorded in.
    Band,
}

/// The swatch for one entry of a chart's key.
pub fn key(ui: &mut Ui, mark: Mark) {
    let p = p(ui);
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(theme::drawing::KEY_SWATCH, theme::drawing::KEY_SWATCH),
        Sense::hover(),
    );
    let painter = ui.painter();
    let left = Pos2::new(rect.left(), rect.center().y);
    let right = Pos2::new(rect.right(), rect.center().y);
    match mark {
        Mark::Fill(color) => {
            painter.rect_filled(rect.shrink(3.0), 2.0, color);
        }
        Mark::Line(color) => {
            painter.add(Shape::line(vec![left, right], Stroke::new(2.0, color)));
        }
        Mark::Dashed(color) => {
            painter.add(Shape::dashed_line(&[left, right], Stroke::new(1.5, color), 4.0, 3.0));
        }
        Mark::Band => {
            painter.rect_filled(rect.shrink(3.0), 2.0, p.unrecorded);
            painter.rect_stroke(rect.shrink(3.0), 2.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
        }
    }
}

/// The key to a chart, drawn under it so it never sits on the data.
pub fn legend(ui: &mut Ui, entries: Vec<(Mark, String)>) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = space::PANEL_GAP + 2.0;
        for (mark, text) in entries {
            key(ui, mark);
            let response = ui.add(egui::Label::new(theme::small(ui, text.clone())).truncate());
            response.on_hover_text(text);
        }
    });
}
