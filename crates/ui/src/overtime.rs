//! Over time: hit rate and compile volume per bucket, with a language filter.

use eframe::egui::{self, Color32, RichText, Stroke, Ui};
use egui_plot::{
    Bar, BarChart, CoordinatesFormatter, Corner, GridInput, GridMark, Legend, Line, LineStyle,
    Plot, PlotBounds, PlotPoint, PlotPoints, PlotResponse, PlotUi, Span, VLine,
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

        let tz = fmt::local_offset();
        let step = bucket_step(&view.buckets, view.range);
        let window = view
            .buckets
            .iter()
            .filter(|bucket| !bucket.gap)
            .map(|bucket| (bucket.start + tz) as f64)
            .fold(None::<(f64, f64)>, |window, start| {
                Some(match window {
                    Some((first, last)) => (first.min(start), last.max(start)),
                    None => (start, start),
                })
            });

        let axes = Axes { window, step, tz };
        ui.label(RichText::new("Hit rate").strong());
        hit_rate_chart(ui, view, hidden, axes, dark);

        ui.add_space(6.0);
        ui.label(RichText::new("Compiles").strong());
        volume_chart(ui, view, hidden, axes, dark);
    });
}

/// What both charts share: the time window, the bucket width and the time zone.
#[derive(Clone, Copy)]
struct Axes {
    /// First and last bucket start shown, if any bucket was recorded.
    window: Option<(f64, f64)>,
    /// Seconds per bucket.
    step: f64,
    /// Seconds to add to a Unix time to get local clock time.
    tz: i64,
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

/// A chart with a time axis: clock times as ticks and a readout of where the
/// pointer is. It can't be zoomed or dragged, so the wheel and a finger keep
/// scrolling the page; that also means it can fit its data afresh every frame,
/// so new buckets are never cut off.
fn time_plot<'a>(
    name: &'static str,
    axes: Axes,
    readout: impl Fn(&PlotPoint) -> String + 'a,
) -> Plot<'a> {
    let (first, last) = axes.window.unwrap_or((0.0, axes.step));
    let step = axes.step;
    let tick = fmt::tick_step(last - first + 2.0 * step);
    let plot = Plot::new(name)
        .height(CHART_HEIGHT)
        .allow_scroll(false)
        .allow_drag(false)
        .allow_zoom(false)
        .allow_boxed_zoom(false)
        .include_x(first - step)
        .include_x(last + step)
        .x_grid_spacer(move |input: GridInput| ticks(input.bounds.0, input.bounds.1, tick))
        .x_axis_formatter(move |mark: GridMark, _range| {
            fmt::tick_label(mark.value.round() as i64, tick)
        })
        .coordinates_formatter(
            Corner::LeftTop,
            CoordinatesFormatter::new(move |point: &PlotPoint, _bounds: &PlotBounds| readout(point)),
        );
    plot.reset()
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

/// Resets as dashed lines and gaps as grey bands, so a gap never reads as zero.
fn marks(plot: &mut PlotUi<'_>, buckets: &[Bucket], step: f64, dark: bool, tz: i64) {
    let warn = style::marks(dark)[1];
    let shade = if dark {
        Color32::WHITE.gamma_multiply(0.08)
    } else {
        Color32::BLACK.gamma_multiply(0.08)
    };
    for bucket in buckets {
        let start = (bucket.start + tz) as f64;
        if bucket.reset {
            plot.vline(
                VLine::new("Reset", start)
                    .stroke(Stroke::new(1.5, warn))
                    .style(LineStyle::Dashed { length: 12.0 }),
            );
        }
        if bucket.gap {
            plot.span(
                Span::new("Not recorded", start..=start + step)
                    .fill(shade)
                    .border_width(0.0),
            );
        }
    }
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

fn hit_rate_chart(
    ui: &mut Ui,
    view: &View,
    hidden: &[String],
    axes: Axes,
    dark: bool,
) {
    let (step, tz) = (axes.step, axes.tz);
    // One line per stretch of buckets that have a hit rate.
    let mut runs: Vec<Vec<PlotPoint>> = Vec::new();
    let mut run: Vec<PlotPoint> = Vec::new();
    for bucket in view.buckets.iter().filter(|bucket| !bucket.gap) {
        let (hits, misses) = split(bucket, hidden);
        match hit_rate(hits, misses) {
            Some(rate) => run.push(PlotPoint::new((bucket.start + tz) as f64, rate * 100.0)),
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
        marks(plot, &view.buckets, step, dark, tz);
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
}

fn volume_chart(
    ui: &mut Ui,
    view: &View,
    hidden: &[String],
    axes: Axes,
    dark: bool,
) {
    let (step, tz) = (axes.step, axes.tz);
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
    .legend(Legend::default().position(Corner::RightTop))
    .default_y_bounds(0.0, top)
    .y_axis_formatter(|mark: GridMark, _| fmt::count(mark.value.max(0.0).round() as u64));

    let width = step * 0.8;
    let (mut from_cache, mut built, mut other) = (vec![], vec![], vec![]);
    let mut any = false;
    for bucket in view.buckets.iter().filter(|bucket| !bucket.gap) {
        let x = (bucket.start + tz) as f64;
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
        marks(plot, &view.buckets, step, dark, tz);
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
}
