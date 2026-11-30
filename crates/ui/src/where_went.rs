//! Where compiles went: one bar split by outcome, with a legend of counts and
//! shares; what happened inside the built share; and why some could not be
//! cached. How each language fared is its own panel ([`languages`]).

use std::sync::Arc;

use eframe::egui::{self, Color32, Sense, Stroke, Ui};
use eframe::epaint::text::Galley;
use sccache_dash_api::{NotCached, View};

use crate::disclosure;
use crate::fmt;
use crate::style::{self, Cell};
use crate::theme;

pub fn section(ui: &mut Ui, view: &View) {
    let totals = &view.totals;
    let p = theme::ui(ui);
    // Five shares of every compiler call; timeouts, cache errors and forced
    // recaches are inside the built share, as sccache counts them.
    let parts: [(&'static str, u64, Color32); 5] = [
        ("From cache", totals.hits, p.from_cache),
        ("Built", totals.misses, p.built),
        ("Not cacheable", totals.not_cacheable, p.not_cacheable),
        ("Unsupported compiler", totals.unsupported_compiler, p.unsupported),
        ("Not a compile", totals.not_compile, p.not_compile),
    ];
    let all: u64 = parts.iter().map(|(_, count, _)| count).sum();
    let percents = fmt::shares(&parts.iter().map(|(_, count, _)| *count).collect::<Vec<_>>());

    style::stacked_bar(ui, &parts, all);
    ui.add_space(6.0);
    let legend: Vec<Vec<Cell>> = parts
        .iter()
        .zip(&percents)
        .map(|((name, count, color), percent)| {
            vec![
                Cell::Marked(*color, theme::body(*name)),
                Cell::Text(theme::number(fmt::count(*count))),
                Cell::Text(theme::number(format!("{percent}%"))),
            ]
        })
        .collect();
    style::table(ui, &[], &legend);

    ui.add_space(theme::space::ITEM);
    ui.add(egui::Label::new(
        theme::small(
            ui,
            format!(
                "Of the built: {} timeouts, {} cache errors, {} forced recaches, {} failed to compile",
                fmt::count(totals.timeouts),
                fmt::count(totals.errors()),
                fmt::count(totals.forced_recaches),
                fmt::count(totals.compile_fails)
            ),
        ),
    ));
}

/// One reason laid out for a width: its line, and the two small paragraphs when it is open.
struct Block {
    name: Arc<Galley>,
    count: Arc<Galley>,
    share: Arc<Galley>,
    /// `None` while the reason is closed.
    meaning: Option<Arc<Galley>>,
    /// `None` when closed, or when sccache gives nothing to do.
    action: Option<Arc<Galley>>,
    /// The line: at least a control tall, taller when the name wraps.
    row: f32,
    open: bool,
}

impl Block {
    fn entry(&self) -> disclosure::Entry {
        disclosure::Entry {
            row: self.row,
            open: self.open,
            meaning: self.meaning.as_ref().map_or(0.0, |g| g.size().y),
            action: self.action.as_ref().map(|g| g.size().y),
        }
    }
}

/// How far the name is from the numbers, and from the dot.
const NAME_GAP: f32 = 8.0;
/// The side of the chevron's triangle box.
const CHEVRON: f32 = 8.0;
/// The hairline between two lines.
const SEPARATOR: f32 = 1.0;

/// Where a reason remembers whether it is open.
fn open_id(reason: &str) -> egui::Id {
    egui::Id::new(("reason-open", reason))
}

fn is_open(ctx: &egui::Context, reason: &NotCached) -> bool {
    let stored = ctx.data(|data| data.get_temp::<bool>(open_id(&reason.reason)));
    disclosure::is_open(stored, reason.fixable)
}

/// Lay every reason out in `width`; counts and shares line up in columns, the name takes the rest.
fn blocks(ui: &Ui, view: &View, width: f32) -> Vec<Block> {
    let number = |text: String| style::galley(ui, theme::number(text), false, f32::INFINITY);
    let numbers: Vec<(Arc<Galley>, Arc<Galley>)> = view
        .not_cached
        .iter()
        .map(|r| (number(fmt::count(r.count)), number(fmt::share(r.count, view.totals.not_cacheable))))
        .collect();
    let widest = |pick: fn(&(Arc<Galley>, Arc<Galley>)) -> &Arc<Galley>| {
        numbers.iter().map(|n| pick(n).size().x).fold(0.0, f32::max)
    };
    let (count_width, share_width) = (widest(|n| &n.0), widest(|n| &n.1));
    let indent = theme::drawing::SEVERITY_DOT + NAME_GAP;
    let name_width = (width - indent - count_width - share_width - CHEVRON - 3.0 * NAME_GAP).max(40.0);
    view.not_cached
        .iter()
        .zip(numbers)
        .map(|(r, (count, share))| {
            let name = style::galley(ui, theme::body(r.name.clone()), true, name_width);
            let open = is_open(ui.ctx(), r);
            let small = |text: &str| style::galley(ui, theme::small(ui, text), true, width - indent);
            Block {
                row: theme::space::CONTROL_HEIGHT.max(name.size().y + 2.0 * theme::space::ITEM),
                name,
                count,
                share,
                meaning: open.then(|| small(&r.meaning)),
                action: (open && !r.action.is_empty()).then(|| small(&r.action)),
                open,
            }
        })
        .collect()
}

/// A triangle in the muted colour: pointing right when closed, down when open.
pub(crate) fn chevron(painter: &egui::Painter, center: egui::Pos2, open: bool, color: Color32) {
    let h = CHEVRON / 2.0;
    let points = if open {
        vec![center + egui::vec2(-h, -h / 2.0), center + egui::vec2(h, -h / 2.0), center + egui::vec2(0.0, h / 2.0 + 1.0)]
    } else {
        vec![center + egui::vec2(-h / 2.0, -h), center + egui::vec2(-h / 2.0, h), center + egui::vec2(h / 2.0 + 1.0, 0.0)]
    };
    painter.add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
}

/// "Why compiles were not cacheable": one line per reason, each with a dot (the warning
/// colour when a setting would fix it, the muted one when it is expected), its plain name,
/// its count and share, and a chevron. Clicking the line shows, in small print under it,
/// what it means and what to do; the reasons a setting would fix start open.
pub fn reasons(ui: &mut Ui, view: &View) {
    if view.not_cached.is_empty() {
        ui.label(theme::small(ui, "Every compile could be cached in this range."));
        return;
    }
    let p = theme::ui(ui);
    let width = ui.available_width();
    let blocks = blocks(ui, view, width);
    let indent = theme::drawing::SEVERITY_DOT + NAME_GAP;
    // Every height is added by hand, so the list is as tall as `reasons_height` says.
    ui.spacing_mut().item_spacing.y = 0.0;
    for (index, (reason, block)) in view.not_cached.iter().zip(&blocks).enumerate() {
        if index > 0 {
            let (gap, _) = ui.allocate_exact_size(egui::vec2(width, SEPARATOR), Sense::hover());
            ui.painter().rect_filled(gap, 0.0, p.grid);
        }
        let (row, response) = ui.allocate_exact_size(egui::vec2(width, block.row), Sense::click());
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, reason.name.as_str())
        });
        if response.clicked() {
            ui.ctx().data_mut(|data| data.insert_temp(open_id(&reason.reason), !block.open));
            ui.ctx().request_repaint();
        }
        let painter = ui.painter();
        if response.hovered() || response.has_focus() {
            painter.rect_filled(row, theme::space::CONTROL_RADIUS, p.hover);
        }
        if response.has_focus() {
            painter.rect_stroke(row, theme::space::CONTROL_RADIUS, Stroke::new(1.0, p.muted), egui::StrokeKind::Inside);
        }
        let side = theme::drawing::SEVERITY_DOT;
        let dot = if reason.fixable { p.warn } else { p.not_cacheable };
        let name_top = row.top() + (block.row - block.name.size().y) / 2.0;
        painter.rect_filled(egui::Rect::from_center_size(egui::pos2(row.left() + side / 2.0, row.center().y), egui::vec2(side, side)), 0.0, dot);
        painter.galley(egui::pos2(row.left() + indent, name_top), block.name.clone(), p.text);
        let chevron_left = row.right() - CHEVRON;
        chevron(painter, egui::pos2(chevron_left + CHEVRON / 2.0, row.center().y), block.open, p.muted);
        let share_left = chevron_left - NAME_GAP - block.share.size().x;
        let at = |galley: &Arc<Galley>, left: f32| {
            egui::pos2(left, row.top() + (block.row - galley.size().y) / 2.0)
        };
        painter.galley(at(&block.share, share_left), block.share.clone(), p.text);
        let count_left = share_left - NAME_GAP - block.count.size().x;
        painter.galley(at(&block.count, count_left), block.count.clone(), p.text);
        let mut opened = false;
        for galley in block.meaning.iter().chain(block.action.as_ref()) {
            ui.add_space(theme::space::LINE);
            let (place, _) = ui.allocate_exact_size(egui::vec2(width, galley.size().y), Sense::hover());
            ui.painter().galley(egui::pos2(place.left() + indent, place.top()), galley.clone(), p.muted);
            opened = true;
        }
        if opened {
            ui.add_space(theme::space::ITEM);
        }
    }
}

/// How tall "Why compiles were not cacheable" is in a panel `panel_width` wide.
pub fn reasons_height(ui: &Ui, view: &View, panel_width: f32) -> f32 {
    let inner = panel_width - 2.0 * theme::space::PANEL_PADDING;
    let entries: Vec<_> = blocks(ui, view, inner).iter().map(Block::entry).collect();
    let list = disclosure::list_height(&entries, theme::space::LINE, theme::space::ITEM, SEPARATOR);
    theme::layout::REASONS_FIXED_HEIGHT + list.max(theme::space::ROW)
}

/// "By language": one row per language, with hits, misses, errors, the hit rate
/// in its state colour, and a bar of hits against misses.
pub fn languages(ui: &mut Ui, view: &View) {
    if view.languages.is_empty() {
        ui.label(theme::small(ui, "No compiles were counted in this range."));
        return;
    }
    let p = theme::ui(ui);
    // The bar is the first thing to go where the columns are too tight to leave it room.
    let with_bars = ui.available_rect_before_wrap().width() >= theme::layout::LANGUAGE_BARS_FROM;
    let mut head = vec!["", "Hits", "Misses", "Errors", "Hit rate"];
    if with_bars {
        head.push("");
    }
    let mut rows: Vec<Vec<Cell>> = view
        .languages
        .iter()
        .map(|language| {
            let rate = crate::overtime::hit_rate(language.hits, language.misses);
            vec![
                Cell::Text(theme::strong(language.name.clone())),
                Cell::Text(theme::number(fmt::count(language.hits))),
                Cell::Text(theme::number(fmt::count(language.misses))),
                Cell::Text(
                    theme::number(fmt::count(language.errors))
                        .color(if language.errors > 0 { p.bad } else { p.text }),
                ),
                Cell::Text(
                    theme::number(fmt::percent(rate)).color(theme::hit_rate_color(rate, p)),
                ),
            ]
        })
        .collect();
    if with_bars {
        for (row, language) in rows.iter_mut().zip(&view.languages) {
            row.push(Cell::Bar(language.hits, language.misses));
        }
    }
    style::table(ui, &head, &rows);
}
