//! Where compiles went: one bar split by outcome, with a legend of counts and
//! shares; what happened inside the built share; and why some could not be
//! cached. How each language fared is its own panel ([`languages`]).

use std::sync::Arc;

use eframe::egui::{self, Color32, Sense, Stroke, Ui};
use eframe::epaint::text::Galley;
use sccache_dash_api::View;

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

/// One reason laid out for a width: its name, numbers and the two small paragraphs.
struct Block {
    name: Arc<Galley>,
    count: Arc<Galley>,
    share: Arc<Galley>,
    meaning: Arc<Galley>,
    /// `None` when sccache gives nothing to do.
    action: Option<Arc<Galley>>,
    /// The first line: the name, or as tall as the name when it wraps.
    row: f32,
}

impl Block {
    /// Its height, counting the room each part is given.
    fn height(&self) -> f32 {
        let line = theme::space::LINE;
        let mut height = self.row + line + self.meaning.size().y + line;
        if let Some(action) = &self.action {
            height += action.size().y + line;
        }
        height
    }
}

/// How far the name is from the numbers, and from the dot.
const NAME_GAP: f32 = 8.0;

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
    let dot = theme::drawing::SEVERITY_DOT + NAME_GAP;
    let name_width = (width - dot - count_width - share_width - 2.0 * NAME_GAP).max(40.0);
    view.not_cached
        .iter()
        .zip(numbers)
        .map(|(r, (count, share))| {
            let name = style::galley(ui, theme::body(r.name.clone()), true, name_width);
            let small = |text: &str| style::galley(ui, theme::small(ui, text), true, width);
            Block {
                row: theme::space::ROW.max(name.size().y + 6.0),
                name,
                count,
                share,
                meaning: small(&r.meaning),
                action: (!r.action.is_empty()).then(|| small(&r.action)),
            }
        })
        .collect()
}

/// "Why compiles were not cacheable": each reason with a dot (the warning colour when a
/// setting would fix it, the muted one when it is expected), its plain name, its count and
/// share, and under it, in small print, what it means and what to do.
pub fn reasons(ui: &mut Ui, view: &View) {
    if view.not_cached.is_empty() {
        ui.label(theme::small(ui, "Every compile could be cached in this range."));
        return;
    }
    let p = theme::ui(ui);
    let width = ui.available_width();
    let blocks = blocks(ui, view, width);
    for (index, (reason, block)) in view.not_cached.iter().zip(&blocks).enumerate() {
        if index > 0 {
            let (gap, _) = ui.allocate_exact_size(egui::vec2(width, theme::space::BETWEEN_PARTS), Sense::hover());
            ui.painter().hline(gap.x_range(), gap.center().y.round() + 0.5, Stroke::new(1.0, p.grid));
        }
        let (row, _) = ui.allocate_exact_size(egui::vec2(width, block.row), Sense::hover());
        let painter = ui.painter();
        let side = theme::drawing::SEVERITY_DOT;
        let dot = if reason.fixable { p.warn } else { p.not_cacheable };
        let name_top = row.top() + (block.row - block.name.size().y) / 2.0;
        painter.circle_filled(egui::pos2(row.left() + side / 2.0, name_top + 8.0), side / 2.0, dot);
        painter.galley(egui::pos2(row.left() + side + NAME_GAP, name_top), block.name.clone(), p.text);
        let share_left = row.right() - block.share.size().x;
        let at = |galley: &Arc<Galley>, right: f32| {
            egui::pos2(right - galley.size().x, row.top() + (block.row - galley.size().y) / 2.0)
        };
        painter.galley(at(&block.share, row.right()), block.share.clone(), p.text);
        painter.galley(at(&block.count, share_left - NAME_GAP), block.count.clone(), p.text);
        for galley in std::iter::once(&block.meaning).chain(block.action.as_ref()) {
            let (place, _) = ui.allocate_exact_size(galley.size(), Sense::hover());
            ui.painter().galley(place.min, galley.clone(), p.muted);
        }
    }
}

/// How tall "Why compiles were not cacheable" is in a panel `panel_width` wide.
pub fn reasons_height(ui: &Ui, view: &View, panel_width: f32) -> f32 {
    let inner = panel_width - 2.0 * (theme::space::PANEL_PADDING + 1.0);
    let blocks = blocks(ui, view, inner);
    let gaps = blocks.len().saturating_sub(1) as f32 * (theme::space::BETWEEN_PARTS + theme::space::LINE);
    let content: f32 = blocks.iter().map(Block::height).sum();
    theme::layout::REASONS_FIXED_HEIGHT + content.max(theme::space::ROW) + gaps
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
