//! UTILITY PLANSET: a utility investigation's plan set in one step
//! (docs/subsurface_utilities.md, "A plan set in one step").
//!
//! What a deliverable of located services is - the services and the drainage
//! as two series of north-up plans along the job, each series opened by an
//! overview of its sheets with the customisation's notes down the left, a
//! three-line note on each run, the extent of the investigation outlined, an
//! aerial photograph faded under it - made from what UTILITY DRAW drew, as
//! the lines a person would type: leaders, the extent, the imagery, the
//! corridor, the sheets, the overviews and the title block. The lines are
//! worked out here, once, from the drawing and the options; each front end
//! runs them through its own executor (the session's run_line, the window's
//! script runner), so every step is the verb it names - logged, undoable,
//! and refused in its own words - and GIS BUFFER and ONLINE run where they
//! live. PREVIEW lists the lines and runs none.
//!
//! REJECTED: one command doing it all inside the interpreter, which cannot
//! reach GDAL (GIS BUFFER) or the window's providers (ONLINE), and would be a
//! second implementation of every step; a script template, which knows
//! nothing of the drawing - its layers to hide, its extent, its corridor.

use katana_core::error::make_error;
use katana_core::text::{format_exact_real, parse_finite_double};
use katana_core::{Error, ErrorCode, Result};
use katana_entity::Geometry;
use katana_geometry::Point2;

use crate::annotation::command_words::command_word;
use crate::document::Document;
use crate::scope_verbs::record_value;

/// The label styles the NSW customisation offers for the two series
/// (resources/customisation/nsw.customisation.json): the defaults when the
/// drawing has them.
const NSW_SERVICE_STYLE: &str = "NSW Utility Service";
const NSW_DRAINAGE_STYLE: &str = "NSW Drainage Pipe";
/// The segment style that writes a pipe's size along it ("375 Ø").
const NSW_PIPE_STYLE: &str = "NSW Pipe Diameter";
/// The auto-label rule the plan set writes the pipes' sizes with.
pub const PIPE_RULE: &str = "planset-pipes";
/// The corridor UTILITY PLANSET lays the tiles along when alignment= names
/// none.
pub const PLANSET_ALIGNMENT: &str = "planset";
/// The layers the plan set writes, under its own top-level layer names: the
/// leaders of each series, and the outline of the investigation.
pub const ANNOTATION_LAYER: &str = "annotation";
pub const EXTENT_LAYER: &str = "extent/investigation";
/// The extent's colour: the magenta of the reference overview's "INDICATES
/// EXTENT OF UTILITY INVESTIGATION" box (the NSW customisation's
/// extent-investigation note is boxed-magenta).
const EXTENT_COLOUR: &str = "#FF00FF";

/// What UTILITY PLANSET is asked for. Lengths are metres.
#[derive(Clone, Debug, PartialEq)]
pub struct PlanSetRequest {
    /// The layer UTILITY DRAW drew the services under ("utilities"), and the
    /// drainage ("drainage"; empty: no drainage series).
    pub services: String,
    pub drainage: String,
    /// The corridor the tiles follow; empty: one through the services that
    /// bends as they do (corridor_along).
    pub alignment: String,
    /// The plans' scale, 1 : scale.
    pub scale: f64,
    /// The sheets' frame; empty: the first the customisation offers, else
    /// the set's.
    pub frame: String,
    pub service_style: String,
    pub drainage_style: String,
    /// A leader each `every` along a run, none on one shorter than
    /// `min_length` (LEADER FOR every= minlength=).
    pub every: f64,
    pub min_length: f64,
    /// The drainage's own every=: a drainage plan notes each pipe between
    /// pits, more often than a services plan notes a main.
    pub drainage_every: f64,
    /// The segment style that writes each pipe's size along it; empty: the
    /// NSW one when the drawing has it, else none.
    pub pipe_style: String,
    /// The extent of the investigation: the runs buffered this far each side,
    /// dissolved; 0: none.
    pub extent: f64,
    /// The provider ONLINE IMPORT takes the photograph from ("nsw-spatial");
    /// empty: none.
    pub imagery: String,
    /// The photograph's opacity on white paper: below 1 it reads faded, the
    /// services over it first.
    pub fade: f64,
    /// Metres the tiles overlap along the corridor.
    pub overlap: f64,
    /// Layers left visible on every plan as well as the series' own.
    pub keep: Vec<String>,
    /// TITLEBLOCK field and value, in the order given.
    pub titles: Vec<(String, String)>,
}

impl PlanSetRequest {
    /// The defaults at 1 : `scale`: a note each fifth of a kilometre per
    /// 1:1000 of scale - 100 m at 1:500, about once on each sheet a run
    /// crosses, as the reference plan set labels them - and none on runs
    /// shorter than 1 % of it (5 m at 1:500: the stubs into pits, which a
    /// pit's own note covers).
    pub fn at_scale(scale: f64) -> Self {
        Self {
            services: String::from("utilities"),
            drainage: String::from("drainage"),
            alignment: String::new(),
            scale,
            frame: String::new(),
            service_style: String::new(),
            drainage_style: String::new(),
            every: 0.2 * scale,
            min_length: 0.01 * scale,
            // 40 m at 1:500: the reference's drainage plans note a pipe about
            // that often, once between most pits.
            drainage_every: 0.08 * scale,
            pipe_style: String::new(),
            extent: 2.0,
            imagery: String::new(),
            // Measured against the reference set's plans: its photograph's mean
            // grey, 164 to 168 of 255 under the services, is what 0.45 gives the
            // NSW imagery here (0.55 gave 158).
            fade: 0.45,
            overlap: 10.0,
            keep: Vec::new(),
            titles: Vec::new(),
        }
    }
}

/// The lines, and what the plan set leaves out and why (a series with
/// nothing drawn, imagery where no window runs ONLINE).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlanSet {
    pub lines: Vec<String>,
    pub notes: Vec<String>,
}

/// Whether `tokens` (the interpreter's words, quotes removed) are a UTILITY
/// PLANSET line to run, not one to preview.
pub fn is_plan_set_run(tokens: &[String]) -> bool {
    tokens.len() >= 2
        && tokens[0].eq_ignore_ascii_case("UTILITY")
        && tokens[1].eq_ignore_ascii_case("PLANSET")
        && !tokens.iter().any(|word| word.eq_ignore_ascii_case("PREVIEW"))
}

/// The request a UTILITY PLANSET line asks for: `args` from PLANSET on.
pub fn plan_set_request(args: &[String]) -> Result<PlanSetRequest> {
    let mut scale = 500.0;
    let mut given: Vec<(String, String)> = Vec::new();
    for word in args.iter().skip(1) {
        if word.eq_ignore_ascii_case("PREVIEW") {
            continue;
        }
        let Some((key, value)) = word.split_once('=') else {
            return Err(make_error(
                ErrorCode::InvalidArgument,
                "UTILITY PLANSET takes key=value options (HELP UTILITY)",
                word.as_str(),
            ));
        };
        let key = key.trim().to_ascii_lowercase();
        if key == "scale" {
            scale = positive(value.trim_start_matches("1:"), "scale=")?;
        } else {
            given.push((key, String::from(value)));
        }
    }
    let mut request = PlanSetRequest::at_scale(scale);
    for (key, value) in given {
        match key.as_str() {
            "services" => request.services = value,
            "drainage" => request.drainage = value,
            "alignment" => request.alignment = value,
            "frame" => request.frame = value,
            "servicestyle" => request.service_style = value,
            "drainagestyle" => request.drainage_style = value,
            "every" => request.every = positive(&value, "every=")?,
            "drainageevery" => request.drainage_every = positive(&value, "drainageevery=")?,
            "pipestyle" => request.pipe_style = value,
            "minlength" => request.min_length = positive(&value, "minlength=")?,
            "extent" => request.extent = not_negative(&value, "extent=")?,
            "imagery" => {
                request.imagery = if value.eq_ignore_ascii_case("off") {
                    String::new()
                } else {
                    value
                }
            }
            "fade" => {
                let fade = not_negative(&value, "fade=")?;
                if fade > 1.0 {
                    return Err(make_error(
                        ErrorCode::InvalidArgument,
                        "fade= is the photograph's opacity, 0 to 1",
                        value.as_str(),
                    ));
                }
                request.fade = fade;
            }
            "overlap" => request.overlap = not_negative(&value, "overlap=")?,
            "keep" => {
                request.keep = value
                    .split(',')
                    .map(str::trim)
                    .filter(|layer| !layer.is_empty())
                    .map(String::from)
                    .collect();
            }
            _ => match key.strip_prefix("title.") {
                Some(field) if !field.is_empty() => {
                    request.titles.push((String::from(field), value));
                }
                _ => {
                    return Err(make_error(
                        ErrorCode::InvalidArgument,
                        "UTILITY PLANSET takes services= drainage= alignment= scale= frame= \
                         servicestyle= drainagestyle= pipestyle= every= drainageevery= \
                         minlength= extent= imagery= fade= overlap= keep= and title.<field>=",
                        format!("{key}=").as_str(),
                    ));
                }
            },
        }
    }
    Ok(request)
}

fn positive(text: &str, what: &str) -> Result<f64> {
    match parse_finite_double(text) {
        Some(value) if value > 0.0 => Ok(value),
        _ => Err(make_error(
            ErrorCode::InvalidArgument,
            format!("{what} is a number more than nothing"),
            text,
        )),
    }
}

fn not_negative(text: &str, what: &str) -> Result<f64> {
    match parse_finite_double(text) {
        Some(value) if value >= 0.0 => Ok(value),
        _ => Err(make_error(
            ErrorCode::InvalidArgument,
            format!("{what} is a number of nothing or more"),
            text,
        )),
    }
}

fn under(layer: &str, prefix: &str) -> bool {
    !prefix.is_empty()
        && (layer == prefix
            || layer
                .strip_prefix(prefix)
                .is_some_and(|rest| rest.starts_with('/')))
}

fn top_level(layer: &str) -> &str {
    layer.split('/').next().unwrap_or(layer)
}

// `key=value`, the value one word of the line (quoted when it holds a blank).
fn option(key: &str, value: &str) -> Result<String> {
    Ok(format!("{key}={}", command_word(value)?))
}

// A number as a line writes it: to the millimetre, in the shortest text that
// reads back.
fn metres(value: f64) -> String {
    format_exact_real((value * 1000.0).round() / 1000.0)
}

/// The straight corridor through `points`: along their principal axis (the
/// eigenvector of their covariance with the larger eigenvalue), from the
/// least to the most of them along it, `margin` beyond each. None for fewer
/// than two distinct points.
pub fn corridor_through(points: &[Point2], margin: f64) -> Option<(Point2, Point2)> {
    if points.len() < 2 {
        return None;
    }
    let n = points.len() as f64;
    let (sx, sy) = points
        .iter()
        .fold((0.0, 0.0), |(x, y), p| (x + p.x, y + p.y));
    let (mx, my) = (sx / n, sy / n);
    let (mut xx, mut xy, mut yy) = (0.0, 0.0, 0.0);
    for p in points {
        let (dx, dy) = (p.x - mx, p.y - my);
        xx += dx * dx;
        xy += dx * dy;
        yy += dy * dy;
    }
    if xx + yy <= 0.0 {
        return None;
    }
    // The axis of a symmetric 2x2 matrix's larger eigenvalue is at half the
    // angle atan2(2 xy, xx - yy).
    let angle = 0.5 * (2.0 * xy).atan2(xx - yy);
    let (ux, uy) = (angle.cos(), angle.sin());
    let (mut least, mut most) = (f64::INFINITY, f64::NEG_INFINITY);
    for p in points {
        let along = (p.x - mx) * ux + (p.y - my) * uy;
        least = least.min(along);
        most = most.max(along);
    }
    least -= margin;
    most += margin;
    Some((
        Point2::new(mx + least * ux, my + least * uy),
        Point2::new(mx + most * ux, my + most * uy),
    ))
}

/// The corridor through `points` that bends as the job does: the points
/// taken in order along their principal axis (corridor_through's), in
/// stretches `step` long, each stretch's middle - its mean along the axis,
/// its median across it, so a stray service on one side does not pull it -
/// a point of the corridor, the first and last carried `margin` past the
/// last point; then the bends no more than a fifth of `step` off the line
/// through their neighbours dropped (Douglas-Peucker), so a straight job is
/// two points, corridor_through's ends, and a job that turns at a junction
/// gets a bend there. None for fewer than two distinct points.
///
/// Rejected: tracing the services' own lines, which turn at every pit and
/// lateral and would lay a tile at each; and a fitted curve, which GENERATE
/// along does not need, its tiles being north-up.
pub fn corridor_along(points: &[Point2], margin: f64, step: f64) -> Option<Vec<Point2>> {
    let (from, to) = corridor_through(points, margin)?;
    let length = from.distance_to(to);
    let usable = step.is_finite() && step > 0.0 && length > 0.0;
    if !usable {
        return Some(vec![from, to]);
    }
    let (ux, uy) = ((to.x - from.x) / length, (to.y - from.y) / length);
    // Along from `from`, and across (to the left of the axis).
    let local: Vec<(f64, f64)> = points
        .iter()
        .map(|p| {
            let (dx, dy) = (p.x - from.x, p.y - from.y);
            (dx * ux + dy * uy, dy * ux - dx * uy)
        })
        .collect();
    let stretches = ((length / step).ceil() as usize).max(1);
    let mut middles: Vec<(f64, f64)> = Vec::new();
    for stretch in 0..stretches {
        let (low, high) = (stretch as f64 * step, (stretch + 1) as f64 * step);
        let last = stretch + 1 == stretches;
        let mut along = 0.0;
        let mut across: Vec<f64> = Vec::new();
        for &(a, c) in &local {
            if a >= low && (a < high || last) {
                along += a;
                across.push(c);
            }
        }
        if across.is_empty() {
            continue;
        }
        across.sort_by(f64::total_cmp);
        let median = across[across.len() / 2];
        middles.push((along / across.len() as f64, median));
    }
    let (Some(&(_, first)), Some(&(_, end))) = (middles.first(), middles.last()) else {
        return Some(vec![from, to]);
    };
    let mut path: Vec<(f64, f64)> = vec![(0.0, first)];
    path.extend(middles.iter().copied());
    path.push((length, end));
    let kept = simplified(&path, 0.2 * step);
    Some(
        kept.iter()
            .map(|&(a, c)| Point2::new(from.x + a * ux - c * uy, from.y + a * uy + c * ux))
            .collect(),
    )
}

// Douglas-Peucker: the points of `path` no more than `tolerance` off the line
// through the ones kept either side of them dropped, the ends kept.
fn simplified(path: &[(f64, f64)], tolerance: f64) -> Vec<(f64, f64)> {
    if path.len() < 3 {
        return path.to_vec();
    }
    let (a, b) = (path[0], path[path.len() - 1]);
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let span = (dx * dx + dy * dy).sqrt();
    let mut worst = (0usize, 0.0f64);
    for (i, p) in path.iter().enumerate().take(path.len() - 1).skip(1) {
        let off = if span > 0.0 {
            ((p.0 - a.0) * dy - (p.1 - a.1) * dx).abs() / span
        } else {
            ((p.0 - a.0).powi(2) + (p.1 - a.1).powi(2)).sqrt()
        };
        if off > worst.1 {
            worst = (i, off);
        }
    }
    if worst.1 <= tolerance {
        return vec![a, b];
    }
    let mut left = simplified(&path[..=worst.0], tolerance);
    let right = simplified(&path[worst.0..], tolerance);
    left.pop();
    left.extend(right);
    left
}

/// The lines UTILITY PLANSET runs for `request` on `document`, in order.
/// `with_window`: the front end runs the window's verbs (ONLINE); without it
/// the imagery is left out and said so. Refused for a drawing with no
/// services drawn, a label style it lacks, or an alignment it does not have.
pub fn plan_set_lines(
    document: &Document,
    request: &PlanSetRequest,
    with_window: bool,
) -> Result<PlanSet> {
    let model = document.model();
    let mut set = PlanSet::default();
    if request.services.is_empty() {
        return Err(Error::new(
            ErrorCode::InvalidArgument,
            "services= names the layer UTILITY DRAW drew the services under",
        ));
    }

    // What each series has drawn: its runs (the polylines), their vertices
    // for the corridor, and the box of all of them for the photograph.
    let mut services_runs = 0usize;
    let mut drainage_runs = 0usize;
    let mut points: Vec<Point2> = Vec::new();
    let mut annotation_count = 0usize;
    let mut extent_count = 0usize;
    model.entities.for_each(|entity| {
        let services = under(&entity.layer, &request.services);
        let drainage = under(&entity.layer, &request.drainage);
        if let Geometry::Polyline(polyline) = &entity.geometry
            && (services || drainage)
        {
            if services {
                services_runs += 1;
            } else {
                drainage_runs += 1;
            }
            points.extend(polyline.vertices.iter().copied());
        }
        if under(&entity.layer, &format!("{ANNOTATION_LAYER}/{}", request.services))
            || under(&entity.layer, &format!("{ANNOTATION_LAYER}/{}", request.drainage))
        {
            annotation_count += 1;
        }
        if under(&entity.layer, EXTENT_LAYER) {
            extent_count += 1;
        }
    });
    if services_runs == 0 {
        return Err(make_error(
            ErrorCode::NotFound,
            "no services drawn under that layer: UTILITY DRAW draws them first",
            request.services.as_str(),
        ));
    }
    let with_drainage = !request.drainage.is_empty() && drainage_runs > 0;
    if !request.drainage.is_empty() && !with_drainage {
        set.notes.push(format!(
            "no drainage is drawn under {}: the set has the services' series only",
            request.drainage
        ));
    }

    let style_of = |asked: &str, nsw: &str, series: &str| -> Result<String> {
        let name = if asked.is_empty() { nsw } else { asked };
        if model.label_styles.contains(name) {
            return Ok(String::from(name));
        }
        Err(make_error(
            ErrorCode::NotFound,
            format!(
                "the drawing has no label style of that name for the {series}' notes: CUSTOMISE \
                 BUILTIN NSW offers the NSW ones, or name one with {series}style="
            ),
            name,
        ))
    };
    let service_style = style_of(&request.service_style, NSW_SERVICE_STYLE, "service")?;
    let drainage_style = if with_drainage {
        style_of(&request.drainage_style, NSW_DRAINAGE_STYLE, "drainage")?
    } else {
        String::new()
    };

    let lines = &mut set.lines;
    lines.push(format!("ANNOSCALE {}", metres(request.scale)));

    // The notes, on layers of their own so each series' plans can hide the
    // other's; a plan set made again replaces the notes it made before.
    let previous_layer = document.current_attributes().layer;
    if annotation_count > 0 {
        lines.push(format!("SELECT LAYERS {ANNOTATION_LAYER}"));
        lines.push(String::from("ERASE"));
    }
    let mut series: Vec<(&str, &str, f64)> =
        vec![(request.services.as_str(), service_style.as_str(), request.every)];
    if with_drainage {
        series.push((request.drainage.as_str(), drainage_style.as_str(), request.drainage_every));
    }
    for (layer, style, every) in &series {
        let notes = format!("{ANNOTATION_LAYER}/{layer}");
        if !model.layers.contains(&notes) {
            lines.push(format!("LAYER NEW {}", command_word(&notes)?));
        }
        lines.push(format!("LAYER SET {}", command_word(&notes)?));
        lines.push(format!(
            "LEADER FOR LAYERS {} {} callout=box every={} minlength={} repeat={} spread=on \
             slide=on WHERE TYPE=polyline",
            command_word(layer)?,
            option("labelstyle", style)?,
            metres(*every),
            metres(request.min_length),
            metres(0.5 * *every)
        ));
    }
    // Each pipe's size written along it, as the reference's drainage plans
    // write "375 Ø": the customisation's segment style, by an auto-label
    // rule onto the drainage's notes, made again each time.
    let pipe_style = if request.pipe_style.is_empty() && model.label_styles.contains(NSW_PIPE_STYLE) {
        String::from(NSW_PIPE_STYLE)
    } else {
        request.pipe_style.clone()
    };
    if with_drainage && !pipe_style.is_empty() {
        if !model.label_styles.contains(&pipe_style) {
            return Err(make_error(
                ErrorCode::NotFound,
                "the drawing has no label style of that name for the pipes' sizes",
                pipe_style.as_str(),
            ));
        }
        if model.label_rules.find(PIPE_RULE).is_some() {
            lines.push(format!("AUTOLABEL RULE DELETE {PIPE_RULE}"));
        }
        lines.push(format!(
            "AUTOLABEL RULE ADD {PIPE_RULE} {} {} type=Polyline {}",
            option("style", &pipe_style)?,
            option("layer", &format!("{}/*", request.drainage))?,
            option("labellayer", &format!("{ANNOTATION_LAYER}/{}", request.drainage))?
        ));
        lines.push(format!("AUTOLABEL RUN {PIPE_RULE}"));
    }
    if !previous_layer.is_empty() {
        lines.push(format!("LAYER SET {}", command_word(&previous_layer)?));
    }

    // The extent of the investigation, magenta, drawn again each time.
    if request.extent > 0.0 {
        if extent_count > 0 {
            lines.push(format!("SELECT LAYERS {EXTENT_LAYER}"));
            lines.push(String::from("ERASE"));
        }
        if !model.layers.contains(EXTENT_LAYER) {
            lines.push(format!("LAYER NEW {EXTENT_LAYER} {EXTENT_COLOUR}"));
        }
        let layers = if with_drainage {
            format!("{},{}", request.services, request.drainage)
        } else {
            request.services.clone()
        };
        lines.push(format!(
            "GIS BUFFER LAYERS {} distance={} dissolve TO LAYER {EXTENT_LAYER} WHERE TYPE=polyline",
            command_word(&layers)?,
            metres(request.extent)
        ));
    }

    // The corridor the tiles follow.
    let tile_height = 0.25 * request.scale; // 250 mm of the A3 tiling area, in metres
    let alignment = if request.alignment.is_empty() {
        if model.alignments.find(PLANSET_ALIGNMENT).is_none() {
            let Some(corridor) = corridor_along(&points, 5.0, 0.5 * tile_height) else {
                return Err(Error::new(
                    ErrorCode::InvalidArgument,
                    "the services drawn are one point: name a corridor with alignment=",
                ));
            };
            let pis: Vec<String> = corridor
                .iter()
                .map(|p| format!("{},{}", metres(p.x), metres(p.y)))
                .collect();
            lines.push(format!("ALIGN NEW {PLANSET_ALIGNMENT} {}", pis.join(" ")));
        } else {
            set.notes.push(format!(
                "the tiles follow the alignment {PLANSET_ALIGNMENT} the drawing has already"
            ));
        }
        String::from(PLANSET_ALIGNMENT)
    } else {
        if model.alignments.find(&request.alignment).is_none() {
            return Err(make_error(
                ErrorCode::NotFound,
                "the drawing has no alignment of that name; ALIGN LIST lists them",
                request.alignment.as_str(),
            ));
        }
        request.alignment.clone()
    };

    // The photograph, over the services' box and half a tile round it, so the
    // overview's key plan has it to the edges of the tiles.
    if !request.imagery.is_empty() {
        if with_window {
            let (mut x0, mut y0, mut x1, mut y1) =
                (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
            for p in &points {
                x0 = x0.min(p.x);
                y0 = y0.min(p.y);
                x1 = x1.max(p.x);
                y1 = y1.max(p.y);
            }
            let margin = 0.5 * tile_height;
            lines.push(String::from("REFS REMOVE IMAGERY"));
            lines.push(format!(
                "ONLINE IMPORT {} imagery area={},{},{},{}",
                command_word(&request.imagery)?,
                metres(x0 - margin),
                metres(y0 - margin),
                metres(x1 + margin),
                metres(y1 + margin)
            ));
            if request.fade < 1.0 {
                lines.push(format!("REFS OPACITY IMAGERY {}", metres(request.fade)));
            }
        } else {
            set.notes.push(String::from(
                "no imagery: ONLINE runs in the window; run the plan set there, or katana \
                 headless with --command",
            ));
        }
    }

    // What every plan hides: each top-level layer that is neither a series'
    // own, nor the notes', nor one asked to be kept - the survey's source
    // strings, ground detail and points the services were drawn from.
    let mut others: Vec<String> = Vec::new();
    for name in model.layers.names() {
        let top = top_level(&name);
        let ours = top == top_level(&request.services)
            || (with_drainage && top == top_level(&request.drainage))
            || top == ANNOTATION_LAYER
            || top == top_level(EXTENT_LAYER)
            || request.keep.iter().any(|kept| under(&name, kept) || top == kept.as_str());
        if !ours && !others.iter().any(|other| other == top) {
            others.push(String::from(top));
        }
    }
    let hidden = |extra: &[String]| -> Result<String> {
        let mut all: Vec<String> = others.clone();
        all.extend(extra.iter().cloned());
        option("hidden", &all.join(","))
    };
    let frame = if !request.frame.is_empty() {
        format!(" {}", option("frame", &request.frame)?)
    } else if let Some(first) = document.customisation_state().plot_frames.first() {
        format!(" {}", option("frame", &first.name)?)
    } else {
        String::new()
    };
    let services_hide = {
        let mut extra = vec![String::from(EXTENT_LAYER)];
        if with_drainage {
            extra.push(request.drainage.clone());
            extra.push(format!("{ANNOTATION_LAYER}/{}", request.drainage));
        }
        hidden(&extra)?
    };
    lines.push(format!(
        "GENERATE along alignment={} scale={} overlap={} series={} {services_hide} \
         alignments=off pointmarks=off{frame} replace=on",
        command_word(&alignment)?,
        metres(request.scale),
        metres(request.overlap),
        command_word(&request.services)?
    ));
    if with_drainage {
        let drainage_hide = hidden(&[
            String::from(EXTENT_LAYER),
            request.services.clone(),
            format!("{ANNOTATION_LAYER}/{}", request.services),
        ])?;
        lines.push(format!(
            "GENERATE along alignment={} scale={} overlap={} series={} {drainage_hide} \
             alignments=off pointmarks=off{frame}",
            command_word(&alignment)?,
            metres(request.scale),
            metres(request.overlap),
            command_word(&request.drainage)?
        ));
    }
    // The overviews show the extent and both series' lines, without their
    // notes, which a key plan's scale makes a blur.
    let overview_hide = hidden(&[String::from(ANNOTATION_LAYER)])?;
    for (layer, _, _) in &series {
        lines.push(format!(
            "GENERATE overview series={} {overview_hide} alignments=off pointmarks=off",
            command_word(layer)?
        ));
    }
    for (field, value) in &request.titles {
        lines.push(format!(
            "TITLEBLOCK {} {}",
            command_word(field)?,
            command_word(value)?
        ));
    }
    Ok(set)
}

/// UTILITY PLANSET ... PREVIEW: the lines, numbered, and what was left out;
/// a line without PREVIEW is run by the front end (is_plan_set_run), and here
/// only refused, naming where it runs.
pub fn plan_set_verb(document: &Document, args: &[String]) -> Result<String> {
    let request = plan_set_request(args)?;
    let preview = args.iter().any(|word| word.eq_ignore_ascii_case("PREVIEW"));
    if !preview {
        return Err(Error::new(
            ErrorCode::Unsupported,
            "UTILITY PLANSET runs its steps through a session's executor (katana_cli, \
             katana_mcp, the window); PREVIEW lists them",
        ));
    }
    let set = plan_set_lines(document, &request, true)?;
    Ok(plan_set_reply(&set))
}

/// `planset lines=N notes=M`, then a `line n= text=` record a line and a
/// `note text=` record a note.
pub fn plan_set_reply(set: &PlanSet) -> String {
    let mut out = vec![format!(
        "planset lines={} notes={}",
        set.lines.len(),
        set.notes.len()
    )];
    for (index, line) in set.lines.iter().enumerate() {
        out.push(format!("line n={} text={}", index + 1, record_value(line)));
    }
    for note in &set.notes {
        out.push(format!("note text={}", record_value(note)));
    }
    out.join("\n")
}
