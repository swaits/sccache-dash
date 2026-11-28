//! Over time: hit rate and compile volume per bucket, with a language filter.
//! Both charts always show the whole selected range; time nothing was recorded
//! in is shaded and labelled once.

use eframe::egui::{self, Color32, RichText, Stroke, Ui};
use egui_plot::{
    Bar, BarChart, CoordinatesFormatter, Corner, GridInput, GridMark, Line, LineStyle, Plot,
    PlotBounds, PlotPoint, PlotPoints, PlotResponse, PlotUi, Span, VLine,
};
use sccache_dash_api::{Bucket, Range, View};

use crate::fmt;
use crate::style;

const CHART_HEIGHT: f32 = 170.0;

/// Hits out of the cacheable compiles; `None` when there were none.
pub fn hit_rate(hits: u64, misses: u64) -> Option<f64> {
    (hits + misses > 0).then(|| hits as f64 / (hits + misses) as f64)
}

pub fn section(ui: &mut Ui, view: &View, hidden: &mut Vec<String>, dark: bool) {
    style::section(ui, "overtime", "Over time", |ui| {
        filter(ui, view, hidden);

        let tz = fmt::local_offset() as f64;
        let step = bucket_step(&view.buckets, view.range);
        let axes = Axes {
            window: range_window(view, step),
            step,
            tz,
            dark,
        };

        ui.label(RichText::new("Hit rate").strong());
        hit_rate_chart(ui, view, hidden, axes);

        ui.add_space(6.0);
        ui.label(RichText::new("Compiles").strong());
        volume_chart(ui, view, hidden, axes);
    });
}

/// Checkboxes that narrow both charts to some languages.
fn filter(ui: &mut Ui, view: &View, hidden: &mut Vec<String>) {
    ui.horizontal_wrapped(|ui| {
        let mut all = hidden.is_empty();
        if ui.checkbox(&mut all, "All languages").changed() {
            *hidden = if all {
                view.languages
                    .iter()
                    .map(|language| language.name.clone())
                    .collect()
            } else {
                Vec::new()
            };
        }
        for language in &view.languages {
            let mut ticked = !hidden.iter().any(|name| name == &language.name);
            if ui.checkbox(&mut ticked, language.name.as_str()).changed() {
                if ticked {
                    hidden.retain(|name| name != &language.name);
                } else {
                    hidden.push(language.name.clone());
                }
            }
        }
    });
    if !hidden.is_empty() {
        ui.label(
            RichText::new(
                "Only the chosen languages are counted. The other outcomes can't be split by \
                 language, so they're left out.",
            )
            .small()
            .weak(),
        );
    }
}

/// How many seconds each bucket covers.
fn bucket_step(buckets: &[Bucket], range: Option<Range>) -> f64 {
    let length = match range {
        Some(Range::Hour) => 3_600.0,
        Some(Range::Day) => 86_400.0,
        Some(Range::Week) => 604_800.0,
        Some(Range::Month) => 2_592_000.0,
        _ => 7_200.0,
    };
    match buckets.len() {
        0 | 1 => length / 120.0,
        count => (buckets[count - 1].start - buckets[0].start) as f64 / (count - 1) as f64,
    }
}

/// The whole selected range as Unix seconds (start, end): a fixed-length range
/// runs back from now by its length, whatever the buckets cover; "since reset"
/// runs from the first bucket to the last one's end.
fn range_window(view: &View, step: f64) -> (f64, f64) {
    let now = view.generated_at as f64;
    let (first, last) = match (view.buckets.first(), view.buckets.last()) {
        (Some(first), Some(last)) => (first.start as f64, last.start as f64 + step),
        _ => (now - step, now),
    };
    match view.range {
        Some(Range::Hour) => (now - 3_600.0, now),
        Some(Range::Day) => (now - 86_400.0, now),
        Some(Range::Week) => (now - 604_800.0, now),
        Some(Range::Month) => (now - 2_592_000.0, now),
        _ => (first, last.max(first + step)),
    }
}

/// The stretches of the window no recorded bucket covers.
fn unrecorded(buckets: &[Bucket], window: (f64, f64), step: f64) -> Vec<(f64, f64)> {
    let mut stretches = Vec::new();
    let mut cursor = window.0;
    for bucket in buckets.iter().filter(|bucket| !bucket.gap) {
        let (from, to) = (bucket.start as f64, bucket.start as f64 + step);
        if from > cursor {
            stretches.push((cursor, from));
        }
        cursor = cursor.max(to);
    }
    if cursor < window.1 {
        stretches.push((cursor, window.1));
    }
    stretches
}

/// What both charts share.
#[derive(Clone, Copy)]
struct Axes {
    /// Start and end of the range in Unix seconds.
    window: (f64, f64),
    /// Seconds per bucket.
    step: f64,
    /// Seconds to add to a Unix time to get local clock time.
    tz: f64,
    dark: bool,
}

/// A chart with a time axis over the whole range: clock times as ticks and a
/// readout of where the pointer is. It can't be zoomed or dragged, so the wheel
/// and a finger keep scrolling the page; that also means it can fit its data
/// afresh every frame, so new buckets are never cut off.
fn time_plot<'a>(
    name: &'static str,
    axes: Axes,
    readout: impl Fn(&PlotPoint) -> String + 'a,
) -> Plot<'a> {
    let (first, last) = (axes.window.0 + axes.tz, axes.window.1 + axes.tz);
    let tick = fmt::tick_step(last - first);
    Plot::new(name)
        .height(CHART_HEIGHT)
        .allow_scroll(false)
        .allow_drag(false)
        .allow_zoom(false)
        .allow_boxed_zoom(false)
        // Exactly the range, edge to edge, with no air either side.
        .default_x_bounds(first, last)
        .x_grid_spacer(move |input: GridInput| ticks(input.bounds.0, input.bounds.1, tick))
        .x_axis_formatter(move |mark: GridMark, _range| {
            fmt::tick_label(mark.value.round() as i64, tick)
        })
        .coordinates_formatter(
            Corner::LeftTop,
            CoordinatesFormatter::new(move |point: &PlotPoint, _bounds: &PlotBounds| readout(point)),
        )
        .reset()
}

fn ticks(from: f64, to: f64, tick: i64) -> Vec<GridMark> {
    let tick = tick.max(1);
    let first = from.ceil() as i64;
    let mut value = first - first.rem_euclid(tick);
    let mut marks = Vec::new();
    while value as f64 <= to {
        marks.push(GridMark {
            value: value as f64,
            step_size: tick as f64,
        });
        value += tick;
    }
    marks
}

/// The shade for time nothing was recorded in.
fn shade(dark: bool) -> Color32 {
    if dark {
        Color32::WHITE.gamma_multiply(0.14)
    } else {
        Color32::BLACK.gamma_multiply(0.12)
    }
}

/// Resets as dashed lines, and everything unrecorded as one grey band per stretch.
fn marks(plot: &mut PlotUi<'_>, buckets: &[Bucket], axes: Axes) {
    let warn = style::marks(axes.dark)[1];
    for bucket in buckets {
        if bucket.reset {
            plot.vline(
                VLine::new("Reset", bucket.start as f64 + axes.tz)
                    .stroke(Stroke::new(1.5, warn))
                    .style(LineStyle::Dashed { length: 12.0 }),
            );
        }
    }
    for (from, to) in unrecorded(buckets, axes.window, axes.step) {
        plot.span(
            Span::new("Not recorded", (from + axes.tz)..=(to + axes.tz))
                .fill(shade(axes.dark))
                .border_width(0.0),
        );
    }
}

/// Whether there is anything to mark: a reset, or time nothing was recorded in.
fn marked(buckets: &[Bucket], axes: Axes) -> (bool, bool) {
    let any_reset = buckets.iter().any(|bucket| bucket.reset);
    let any_gap = !unrecorded(buckets, axes.window, axes.step).is_empty();
    (any_reset, any_gap)
}

/// The key to a chart, drawn under it so it never sits on the data.
fn legend(ui: &mut Ui, entries: Vec<(style::Mark, &'static str)>) {
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 14.0;
        for (mark, text) in entries {
            style::key(ui, mark);
            ui.label(RichText::new(text).small().weak());
        }
    });
}

fn overlay(ui: &mut Ui, chart: &PlotResponse<()>, text: &str) {
    ui.painter().text(
        chart.response.rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        egui::TextStyle::Body.resolve(ui.style()),
        ui.visuals().weak_text_color(),
    );
}

/// Hits and misses of a bucket, for the languages that are ticked.
fn split(bucket: &Bucket, hidden: &[String]) -> (u64, u64) {
    if hidden.is_empty() {
        (bucket.hits, bucket.misses)
    } else {
        bucket
            .languages
            .iter()
            .filter(|(name, _, _)| !hidden.contains(name))
            .fold((0, 0), |(hits, misses), (_, hits_here, misses_here)| {
                (hits + hits_here, misses + misses_here)
            })
    }
}

fn hit_rate_chart(ui: &mut Ui, view: &View, hidden: &[String], axes: Axes) {
    // One line per stretch of buckets that have a hit rate.
    let mut runs: Vec<Vec<PlotPoint>> = Vec::new();
    let mut run: Vec<PlotPoint> = Vec::new();
    for bucket in view.buckets.iter().filter(|bucket| !bucket.gap) {
        let (hits, misses) = split(bucket, hidden);
        match hit_rate(hits, misses) {
            Some(rate) => run.push(PlotPoint::new(
                bucket.start as f64 + axes.tz,
                rate * 100.0,
            )),
            None if !run.is_empty() => runs.push(std::mem::take(&mut run)),
            None => {}
        }
    }
    if !run.is_empty() {
        runs.push(run);
    }

    let plot = time_plot(
        "hit-rate-chart",
        axes,
        |point| format!("{} · {:.0}%", fmt::moment_text(point.x.round() as i64), point.y),
    )
    .default_y_bounds(0.0, 100.0)
    // A mark every quarter, so the axis reads 0%, 25%, 50%, 75%, 100%.
    .y_grid_spacer(|_: GridInput| {
        (0..=4)
            .map(|quarter| GridMark {
                value: quarter as f64 * 25.0,
                step_size: 25.0,
            })
            .collect()
    })
    .y_axis_formatter(|mark: GridMark, _| format!("{:.0}%", mark.value));
    let chart = plot.show(ui, |plot| {
        marks(plot, &view.buckets, axes);
        for points in &runs {
            plot.line(
                Line::new("Hit rate", PlotPoints::Owned(points.clone()))
                    .color(style::CACHE)
                    .width(2.0),
            );
        }
    });
    if runs.is_empty() {
        overlay(ui, &chart, "No cacheable compiles in this range");
    }
    let (any_reset, any_gap) = marked(&view.buckets, axes);
    let mut entries = vec![(style::Mark::Line(style::CACHE), "Hit rate")];
    if any_reset {
        entries.push((style::Mark::Dashed(style::marks(axes.dark)[1]), "Reset"));
    }
    if any_gap {
        entries.push((style::Mark::Band(axes.dark), "Not recorded"));
    }
    legend(ui, entries);
}

fn volume_chart(ui: &mut Ui, view: &View, hidden: &[String], axes: Axes) {
    // The tallest stack of one bucket, with a little air above it.
    let top = view
        .buckets
        .iter()
        .filter(|bucket| !bucket.gap)
        .fold(4.0_f64, |top, bucket| {
            let (hits, misses) = split(bucket, hidden);
            let other = if hidden.is_empty() { bucket.other } else { 0 };
            top.max((hits + misses + other) as f64 * 1.1)
        });
    let plot = time_plot(
        "volume-chart",
        axes,
        |point| fmt::moment_text(point.x.round() as i64),
    )
    .default_y_bounds(0.0, top)
    .y_axis_formatter(|mark: GridMark, _| fmt::count(mark.value.max(0.0).round() as u64));

    let width = axes.step * 0.8;
    let (mut from_cache, mut built, mut other) = (vec![], vec![], vec![]);
    let mut any = false;
    for bucket in view.buckets.iter().filter(|bucket| !bucket.gap) {
        let x = bucket.start as f64 + axes.tz;
        let (hits, misses) = split(bucket, hidden);
        for (bars, count) in [
            (&mut from_cache, hits),
            (&mut built, misses),
            (&mut other, bucket.other),
        ] {
            if count > 0 {
                bars.push(Bar::new(x, count as f64));
                any = true;
            }
        }
    }

    let chart = plot.show(ui, |plot| {
        marks(plot, &view.buckets, axes);
        let from_cache = BarChart::new("From cache", from_cache)
            .width(width)
            .color(style::CACHE);
        let built = BarChart::new("Built", built)
            .width(width)
            .color(style::BUILT)
            .stack_on(&[&from_cache]);
        let other = BarChart::new("Not cacheable and other", other)
            .width(width)
            .color(style::NOT_CACHEABLE)
            .stack_on(&[&built]);
        plot.bar_chart(from_cache);
        plot.bar_chart(built);
        if hidden.is_empty() {
            plot.bar_chart(other);
        }
    });
    if !any {
        overlay(ui, &chart, "Nothing recorded in this range");
    }
    let (any_reset, any_gap) = marked(&view.buckets, axes);
    let mut entries = vec![
        (style::Mark::Fill(style::CACHE), "From cache"),
        (style::Mark::Fill(style::BUILT), "Built"),
    ];
    if hidden.is_empty() {
        entries.push((style::Mark::Fill(style::NOT_CACHEABLE), "Not cacheable and other"));
    }
    if any_reset {
        entries.push((style::Mark::Dashed(style::marks(axes.dark)[1]), "Reset"));
    }
    if any_gap {
        entries.push((style::Mark::Band(axes.dark), "Not recorded"));
    }
    legend(ui, entries);
}
