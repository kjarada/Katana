//! Leader notes kept apart (docs/annotation.md, "Keeping notes apart"): LEADER
//! SPREAD and LEADER FOR's spread=on move the note end of each leader whose
//! note would sit on another note, on another leader's line, on the
//! drawing's words or across its linework to the first clear place around
//! it, its tip staying where it is - or, with slide=on, slid along the line
//! it is on to a place where its note says the same (Placing::best_sliding).
//!
//! The leaders are taken in order. One whose note is clear of the notes and
//! leader lines placed before it - and of the leaders not being spread, which
//! do not move - and of the drawing's words and linework stays where it is;
//! one that is not has its last vertex tried on a ring of places around the
//! vertex before it, in sixteen directions starting with its own and at
//! growing distances, and takes the first where its note and its line meet
//! nothing; with none clear it takes the place that meets the least and is
//! counted, said, never hidden. Greedy and in a fixed order, so the same
//! drawing spreads the same way every time.
//!
//! What is met is weighed in tiers (Meeting): a note on a note or on the
//! drawing's words (a text, a dimension's figures, a label where LABEL LAYOUT
//! puts it) hides words and weighs most; then a note on a leader line or a
//! leader line through a note, which a reader follows past; then, lightest,
//! a note across linework - the drawn lines, arcs and curves - which a reader
//! still reads through. A note left across linework only, with nowhere
//! clear of everything, is not counted as overlapping but on its own
//! (SpreadCount::on_linework). Only the note is tested against words and
//! linework, never the leader line: the line must reach its own target, which
//! is often a word or a line itself.
//!
//! A note is measured as the leader draws it (leader_draw::build_leader) at
//! the annotation scale, with the estimated text measure the command line
//! has (the window's fonts differ by a little; the gap= clearance, paper
//! millimetres, takes that up). Rejected: a global optimiser, which would
//! move notes nobody asked to move and could not say why each went where it
//! did.

use std::fmt;

use katana_commands::{ChangeSet, ChangeSetCommand, CommandPtr};
use katana_core::error::make_error;
use katana_core::text::format_exact_real;
use katana_core::{Error, ErrorCode, Result};
use katana_entity::annotation::annotation_model_size;
use katana_entity::anchor::resolve_anchor;
use katana_entity::leader_values::leader_note;
use katana_entity::{AnchorPoint, Entity, EntityId, Geometry, LeaderContext, LeaderGeometry, Model};
use katana_geometry::{Box2, Point2, Segment2, Vec2};

use crate::annotation::drawing::TextMeasure;
use crate::annotation::label_layout::{
    GRID_CELL_MILLIMETRES, Grid, KEEP_OUT_LIMIT, LabelLayoutOptions, append_linework, append_path,
    convex_overlap, dimension_text_box, label_entities, label_keep_out, layout_labels,
    segment_meets_convex,
};
use crate::annotation::leader_draw::{build_leader_level, code_properties};
use crate::annotation::leader_edit::{anchor_at_station, linear_length};
use crate::annotation::text_layout::layout_text_entity;
use crate::dimension_draw::{build_dimension, resolve_dimension_style};
use crate::layer_overrides::NO_LAYER_OVERRIDES;
use crate::selection::is_drawn;

/// The clearance between notes when none is asked for: a millimetre on
/// paper, more than the estimated text measure is off by on the window's
/// fonts at a leader's 2.5 mm text, and a gap a reader sees as one.
pub const DEFAULT_GAP_MM: f64 = 1.0;

/// The directions tried, in degrees from the note's own direction: its own
/// first, then turning away from it either side by a sixteenth of a turn at a
/// time, then the opposite. Eight directions left a third of the 50 notes of a
/// field file's services overlapping in the clusters at a corridor's ends,
/// where the clear places lie between them.
const TURNS: [f64; 16] = [
    0.0, 22.5, -22.5, 45.0, -45.0, 67.5, -67.5, 90.0, -90.0, 112.5, -112.5, 135.0, -135.0, 157.5,
    -157.5, 180.0,
];

/// The distances tried, as multiples of the note's own distance from the
/// vertex before it: as it is, then further out - a longer leader line
/// rather than a note over another. Out to twelve: at 1:250 a note's 10 mm
/// leg is 2.5 m, and the open ground beside a junction of some 30 services
/// was 20 to 30 m off.
const REACHES: [f64; 11] = [1.0, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0, 12.0];

/// What a placed leader puts in the next one's way: its note's outlines (the
/// text boxes and a callout's frame), grown by the gap, and its line.
struct Placed {
    notes: Vec<Vec<Point2>>,
    line: Vec<Point2>,
    extent: Box2,
    /// How near another leader's line may come to this one's tip before it
    /// runs over the arrowhead: the arrow's own length, model units.
    tip_room: f64,
}

fn grown(polygon: &[Point2], gap: f64) -> Vec<Point2> {
    if polygon.is_empty() {
        return Vec::new();
    }
    let mut centre = Vec2::new(0.0, 0.0);
    for point in polygon {
        centre += Vec2::new(point.x, point.y);
    }
    let centre = Point2::new(
        centre.x / polygon.len() as f64,
        centre.y / polygon.len() as f64,
    );
    polygon
        .iter()
        .map(|&point| {
            let out = point - centre;
            let length = out.length();
            if length > 0.0 {
                point + out * (gap / length)
            } else {
                point
            }
        })
        .collect()
}

fn extent_of<'a>(points: impl IntoIterator<Item = &'a Point2>) -> Box2 {
    let mut extent = Box2::default();
    for &point in points {
        extent.expand(point);
    }
    extent
}

fn boxes_meet(a: &Box2, b: &Box2) -> bool {
    !(a.empty() || b.empty())
        && a.min.x <= b.max.x
        && b.min.x <= a.max.x
        && a.min.y <= b.max.y
        && b.min.y <= a.max.y
}

fn cross(o: Point2, a: Point2, b: Point2) -> f64 {
    (a - o).cross(b - o)
}

/// Whether `point` is inside the convex `polygon` (either winding).
fn inside(polygon: &[Point2], point: Point2) -> bool {
    if polygon.len() < 3 {
        return false;
    }
    let mut sign = 0.0;
    for (at, &start) in polygon.iter().enumerate() {
        let end = polygon[(at + 1) % polygon.len()];
        let side = cross(start, end, point);
        if side == 0.0 {
            continue;
        }
        if sign == 0.0 {
            sign = side;
        } else if (side > 0.0) != (sign > 0.0) {
            return false;
        }
    }
    true
}

/// Whether the segments a-b and c-d cross (touching ends count as apart).
fn segments_cross(a: Point2, b: Point2, c: Point2, d: Point2) -> bool {
    let (d1, d2) = (cross(a, b, c), cross(a, b, d));
    let (d3, d4) = (cross(c, d, a), cross(c, d, b));
    ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0))
        && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0))
}

/// Whether the path `line` meets the convex `polygon`.
fn line_meets(line: &[Point2], polygon: &[Point2]) -> bool {
    if polygon.len() < 3 {
        return false;
    }
    if line.iter().any(|&point| inside(polygon, point)) {
        return true;
    }
    line.windows(2).any(|piece| {
        (0..polygon.len()).any(|at| {
            segments_cross(
                piece[0],
                piece[1],
                polygon[at],
                polygon[(at + 1) % polygon.len()],
            )
        })
    })
}

/// What spreading keeps between notes, and which way they read.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpreadRoom {
    /// The clearance between notes, in model units.
    pub gap: f64,
    /// The model direction of the sheet's horizontal in the view the notes
    /// are read in (build_leader_level, and the labels laid out among them,
    /// LabelLayoutOptions::horizontal): a sheet's plan's rotation (the sheet
    /// painter turns the view by minus it), 0 for a view that is not turned.
    pub horizontal: f64,
    /// slide=on: a leader whose tip is along a line, with nowhere clear for
    /// its note near the tip, may have its tip slid along that line to a
    /// place where its note says the same (`Placing::best_sliding`).
    pub slide: bool,
}

/// The leader as drawn, as what it puts in the way.
fn placed_of(
    model: &Model,
    leader: &LeaderGeometry,
    scale: f64,
    measure: &TextMeasure,
    context: &LeaderContext,
    room: SpreadRoom,
) -> Placed {
    let drawing = build_leader_level(model, leader, scale, measure, context, room.horizontal);
    let gap = room.gap;
    let notes: Vec<Vec<Point2>> = drawing
        .text_boxes
        .iter()
        .chain(drawing.outlines.iter())
        .map(|polygon| grown(polygon, gap))
        .collect();
    let line = drawing.strokes.first().cloned().unwrap_or_default();
    let tip_room = annotation_model_size(leader.arrow_size.max(1.0), scale);
    let mut extent = extent_of(notes.iter().flatten().chain(line.iter()));
    if let Some(&tip) = line.first() {
        // The arrowhead's room about the tip is in the way too.
        extent.expand(tip - Vec2::new(tip_room, tip_room));
        extent.expand(tip + Vec2::new(tip_room, tip_room));
    }
    Placed {
        notes,
        line,
        extent,
        tip_room,
    }
}

/// What the leader `candidate` meets of `placed` and of the drawing: how
/// many notes and words its note lies on, how many leaders it otherwise
/// meets - its note on their line, or its line on their note - how many
/// lines it crosses, and whether its note crosses linework. Ordered so that a
/// note on a note or on words, which hides them, weighs more than any number
/// of lines through notes, which a reader follows past, those more than lines
/// crossing, and all of them more than linework under a note, which a reader
/// reads through.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Meeting {
    notes: usize,
    lines: usize,
    /// Leader lines that cross this one's, or run over its arrowhead, or
    /// whose arrowhead this one's line runs over: each read along a wrong
    /// line at the crossing (the owner, 2026-12-09: "i dont like when leaders
    /// arrows and lines overlap").
    crossings: usize,
    linework: bool,
}

impl Meeting {
    /// Clear of every note, word and leader line, linework aside.
    fn apart(self) -> bool {
        self.notes == 0 && self.lines == 0
    }

    fn clear(self) -> bool {
        self.apart() && self.crossings == 0 && !self.linework
    }
}

/// What the drawing puts in a note's way besides leaders: its words - the
/// text boxes of texts, of dimensions' figures and of labels where LABEL
/// LAYOUT places them, grown by the gap as a placed note is - and its
/// linework, each bucketed in a grid of the label placer's cell, so a note is
/// tested against what is near it and not against every line of a drawing
/// of tens of thousands.
struct Obstacles {
    words: Vec<Vec<Point2>>,
    word_grid: Grid,
    linework: Vec<Segment2>,
    line_grid: Grid,
}

/// Every drawn entity's words and linework (is_drawn, no view's layer
/// overrides: what LABEL LAYOUT keeps labels out of), leaders aside - they are
/// spread_notes' own - up to KEEP_OUT_LIMIT segments.
fn obstacles_of(
    model: &Model,
    scale: f64,
    measure: &TextMeasure,
    context: &LeaderContext,
    room: SpreadRoom,
) -> Obstacles {
    let mut words: Vec<Vec<Point2>> = Vec::new();
    let mut linework: Vec<Segment2> = Vec::new();
    model.entities.for_each(|entity| {
        if matches!(entity.geometry, Geometry::Label(_) | Geometry::Leader(_))
            || !is_drawn(model, entity, &NO_LAYER_OVERRIDES)
        {
            return;
        }
        append_linework(&entity.geometry, &mut linework, KEEP_OUT_LIMIT);
        match &entity.geometry {
            Geometry::Text(text) => {
                words.extend(layout_text_entity(model, text, scale, measure).text_boxes);
            }
            Geometry::Dimension(dimension) => {
                let drawn =
                    build_dimension(dimension, resolve_dimension_style(model, entity), scale);
                for line in &drawn.extension_lines {
                    append_path(&[line.start, line.end], false, &mut linework, KEEP_OUT_LIMIT);
                }
                if drawn.has_dimension_line {
                    let line = drawn.dimension_line;
                    append_path(&[line.start, line.end], false, &mut linework, KEEP_OUT_LIMIT);
                }
                for curve in &drawn.curves {
                    append_path(curve, false, &mut linework, KEEP_OUT_LIMIT);
                }
                words.extend(dimension_text_box(&drawn).map(Vec::from));
            }
            _ => {}
        }
    });
    // The labels where the command line's LABEL LAYOUT puts them (kept out of
    // the drawing as it stands, these leaders' notes where they are now), read
    // level in the same view as the notes.
    let labels: Vec<&Entity> = label_entities(model)
        .into_iter()
        .filter(|entity| is_drawn(model, entity, &NO_LAYER_OVERRIDES))
        .collect();
    if !labels.is_empty() {
        let options = LabelLayoutOptions {
            scale,
            measure: measure.clone(),
            linework: label_keep_out(model, scale, measure, KEEP_OUT_LIMIT, context),
            horizontal: room.horizontal,
            ..LabelLayoutOptions::default()
        };
        let layout = layout_labels(model, &labels, &options);
        for piece in layout.placed.iter().chain(&layout.marks_only) {
            words.extend(piece.drawing.text_boxes.iter().cloned());
            for stroke in &piece.drawing.strokes {
                append_path(stroke, false, &mut linework, KEEP_OUT_LIMIT);
            }
            for outline in &piece.drawing.outlines {
                append_path(outline, true, &mut linework, KEEP_OUT_LIMIT);
            }
        }
    }
    let words: Vec<Vec<Point2>> = words
        .iter()
        .filter(|word| word.len() >= 3)
        .map(|word| grown(word, room.gap))
        .collect();
    let cell = annotation_model_size(GRID_CELL_MILLIMETRES, scale);
    let mut word_grid = Grid::new(cell);
    for (index, word) in words.iter().enumerate() {
        word_grid.insert(&extent_of(word), index);
    }
    let mut line_grid = Grid::new(cell);
    for (index, line) in linework.iter().enumerate() {
        line_grid.insert(&line.bounding_box(), index);
    }
    Obstacles {
        words,
        word_grid,
        linework,
        line_grid,
    }
}

impl Obstacles {
    /// How many of the drawing's words `notes` lie on, each counted once
    /// however many cells or note outlines find it.
    fn words_under(&self, notes: &[Vec<Point2>]) -> usize {
        let mut under: Vec<usize> = Vec::new();
        for note in notes {
            let bounds = extent_of(note);
            if note.len() < 3 || bounds.empty() {
                continue;
            }
            let mut lies_on = |index: usize| {
                if convex_overlap(note, &self.words[index]) {
                    under.push(index);
                }
                // Every word near is looked at: they are counted, not only found.
                false
            };
            self.word_grid.any_near(&bounds, &mut lies_on);
            for &index in &self.word_grid.oversized {
                lies_on(index);
            }
        }
        under.sort_unstable();
        under.dedup();
        under.len()
    }

    /// Whether `notes` cross any of the drawing's linework.
    fn crosses_linework(&self, notes: &[Vec<Point2>]) -> bool {
        notes.iter().any(|note| {
            let bounds = extent_of(note);
            if note.len() < 3 || bounds.empty() {
                return false;
            }
            let meets = |index: usize| segment_meets_convex(note, &self.linework[index]);
            self.line_grid.any_near(&bounds, meets)
                || self.line_grid.oversized.iter().any(|&index| meets(index))
        })
    }
}

fn conflicts<'p>(
    candidate: &Placed,
    placed: impl IntoIterator<Item = &'p Placed>,
    obstacles: &Obstacles,
) -> Meeting {
    let mut meeting = Meeting {
        notes: obstacles.words_under(&candidate.notes),
        linework: obstacles.crosses_linework(&candidate.notes),
        ..Meeting::default()
    };
    for other in placed {
        if !boxes_meet(&candidate.extent, &other.extent) {
            continue;
        }
        let on_note = candidate.notes.iter().any(|note| {
            other
                .notes
                .iter()
                .any(|theirs| convex_overlap(note, theirs))
        });
        if on_note {
            meeting.notes += 1;
        } else if candidate
            .notes
            .iter()
            .any(|note| line_meets(&other.line, note))
            || other
                .notes
                .iter()
                .any(|theirs| line_meets(&candidate.line, theirs))
        {
            meeting.lines += 1;
        } else if lines_cross(&candidate.line, &other.line)
            || passes_tip(&candidate.line, &other.line, other.tip_room)
            || passes_tip(&other.line, &candidate.line, candidate.tip_room)
        {
            meeting.crossings += 1;
        }
    }
    meeting
}

/// Whether two leader lines cross, a piece of one across a piece of the other
/// (ends touching count as apart, as segments_cross has them).
fn lines_cross(a: &[Point2], b: &[Point2]) -> bool {
    a.windows(2).any(|ours| {
        b.windows(2)
            .any(|theirs| segments_cross(ours[0], ours[1], theirs[0], theirs[1]))
    })
}

/// Whether `line` runs within `room` of the tip of `other` - over its
/// arrowhead - other than at its own tip: two leaders to one place share a
/// tip, and that is not one across the other's arrow.
fn passes_tip(line: &[Point2], other: &[Point2], room: f64) -> bool {
    let Some(&tip) = other.first() else {
        return false;
    };
    let own_tip = line.first().copied();
    if own_tip.is_some_and(|own| (own - tip).length() <= room) {
        return false;
    }
    line.windows(2)
        .any(|piece| distance_to_segment(tip, piece[0], piece[1]) < room)
}

fn distance_to_segment(point: Point2, a: Point2, b: Point2) -> f64 {
    let along = b - a;
    let squared = along.dot(along);
    let t = if squared > 0.0 {
        ((point - a).dot(along) / squared).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (point - (a + along * t)).length()
}

/// What spreading did: how many leaders were looked at, how many had their
/// note moved, and how many still meet another with nowhere clear to go -
/// of those, how many still lie on another's note or on the drawing's words
/// (the rest only have a leader line through a note) - and which, by their
/// place in the order given, so that a reply can name them for a person or
/// an agent to move by hand. Apart from those, how many are clear of every
/// note, word and leader line but still lie across linework, having nowhere
/// clear of that too: not overlapping, and not named.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpreadCount {
    pub count: usize,
    pub moved: usize,
    pub overlapping: usize,
    pub on_notes: usize,
    pub on_linework: usize,
    /// Clear of every note and word, but with a leader line still crossing
    /// another's, or over another's arrowhead, having nowhere clear of that:
    /// not overlapping, and counted apart (`crossing=`).
    pub crossing: usize,
    pub still: Vec<usize>,
}

/// `leaders` - in the order given - moved apart from each other, from the
/// `fixed` leaders of the model, which stay as they are, and from the
/// model's drawn words and linework: each note end (last vertex) at the
/// first clear place of the ring around the vertex before it. A leader with
/// fewer than two vertices or with no note is left as it is.
pub fn spread_notes(
    model: &Model,
    leaders: &mut [LeaderGeometry],
    fixed: &[EntityId],
    scale: f64,
    measure: &TextMeasure,
    context: &LeaderContext,
    room: SpreadRoom,
) -> SpreadCount {
    let obstacles = obstacles_of(model, scale, measure, context, room);
    let place = Placing {
        model,
        scale,
        measure,
        context,
        room,
        obstacles: &obstacles,
    };
    let started: Vec<Vec<Point2>> = leaders.iter().map(|leader| leader.vertices.clone()).collect();
    let mut count = spread_once(&place, leaders, fixed);
    // Spread again from where the last spread left them while that is better, at most
    // SPREAD_RUNS in all: a pass in order from better places finds places one from the first
    // places did not (2026-12-14: on the field file's services a second spread took the
    // crossings left from 8 to 4). Every run is the same code, so the result is as
    // deterministic as one.
    for _ in 1..SPREAD_RUNS {
        let mut again = leaders.to_vec();
        let next = spread_once(&place, &mut again, fixed);
        if outcome(&next) >= outcome(&count) {
            break;
        }
        leaders.clone_from_slice(&again);
        count = next;
    }
    count.moved = leaders
        .iter()
        .zip(&started)
        .filter(|(leader, before)| leader.vertices != **before)
        .count();
    count
}

/// How many spreads a spread makes at most (spread_notes): each after the first goes on only
/// while the last lowered what was left.
const SPREAD_RUNS: usize = 3;

/// What a spread left, worst first, for comparing two: overlapping notes, those on another's note,
/// crossing lines, notes on linework.
fn outcome(count: &SpreadCount) -> (usize, usize, usize, usize) {
    (count.overlapping, count.on_notes, count.crossing, count.on_linework)
}

/// One spread of `leaders` against the `fixed` leaders and the drawing, as `place` measures them.
fn spread_once(place: &Placing<'_>, leaders: &mut [LeaderGeometry], fixed: &[EntityId]) -> SpreadCount {
    let (model, scale, measure, context, room, obstacles) = (
        place.model,
        place.scale,
        place.measure,
        place.context,
        place.room,
        place.obstacles,
    );
    let mut placed: Vec<Placed> = fixed
        .iter()
        .filter_map(
            |&id| match model.entities.find(id).map(|entity| &entity.geometry) {
                Some(Geometry::Leader(leader)) => {
                    Some(placed_of(model, leader, scale, measure, context, room))
                }
                _ => None,
            },
        )
        .collect();
    let first = placed.len();
    let started: Vec<Vec<Point2>> = leaders.iter().map(|leader| leader.vertices.clone()).collect();
    // In order, each against those placed before it.
    for leader in leaders.iter_mut() {
        let here = placed_of(model, leader, scale, measure, context, room);
        if leader.vertices.len() < 2
            || here.notes.is_empty()
            || conflicts(&here, &placed, obstacles).clear()
        {
            placed.push(here);
            continue;
        }
        match place.best_sliding(leader, &placed) {
            Some((_, moved, shape)) => {
                *leader = moved;
                placed.push(shape);
            }
            None => placed.push(here),
        }
    }
    // Then each that still meets another - a line crossed by one placed after
    // it, which the first pass could not see - again, against all the others:
    // two passes, so a leader moved here is seen by those after it.
    for _ in 0..2 {
        place_again(leaders, &mut placed, first, place);
    }
    // Then, in rounds, the crossings that are left worked at: crossing pairs
    // trade note places (trade_pairs), each knot of crossing leaders has its
    // notes dealt out in its tips' order (order_columns), and each leader not
    // clear is searched for again (place_again) - each step kept only where
    // it meets less. A round frees places the next can use, so the rounds go
    // on while one lowers what the leaders meet in all, at most
    // IMPROVE_ROUNDS (2026-12-14: one round left 8 of the field file's 34
    // service notes crossing, which a second spread took to 4).
    let all: Vec<usize> = (first..first + leaders.len()).collect();
    let mut weight = weight_of(&placed, &all, obstacles);
    for _ in 0..IMPROVE_ROUNDS {
        place.trade_pairs(leaders, &mut placed, first);
        place.order_columns(leaders, &mut placed, first);
        place_again(leaders, &mut placed, first, place);
        let now = weight_of(&placed, &all, obstacles);
        if now >= weight {
            break;
        }
        weight = now;
    }
    // What came of it, each leader measured against every other as they lie.
    let mut count = SpreadCount {
        count: leaders.len(),
        ..SpreadCount::default()
    };
    for (index, leader) in leaders.iter().enumerate() {
        if leader.vertices != started[index] {
            count.moved += 1;
        }
        let at = first + index;
        if leader.vertices.len() < 2 || placed[at].notes.is_empty() {
            continue;
        }
        let others = all_but(&mut placed, at);
        let met = conflicts(&others.1, &others.0, obstacles);
        others.restore(&mut placed, at);
        if !met.apart() {
            count.overlapping += 1;
            if met.notes > 0 {
                count.on_notes += 1;
            }
            count.still.push(index);
        } else if met.crossings > 0 {
            count.crossing += 1;
        } else if met.linework {
            count.on_linework += 1;
        }
    }
    count
}

/// Every placed leader but the one at `at`, and that one: taken out to be
/// measured against the rest, and put back by restore.
struct Without(Vec<Placed>, Placed);

/// One pass over `leaders` (placed from `first` on in `placed`): each that is
/// not clear of all the others as they now lie - a line crossed by one placed
/// after it, which a pass in order could not see - searched again against
/// all of them, and moved when the search finds a place that meets less.
fn place_again(
    leaders: &mut [LeaderGeometry],
    placed: &mut Vec<Placed>,
    first: usize,
    place: &Placing<'_>,
) {
    for (index, leader) in leaders.iter_mut().enumerate() {
        let at = first + index;
        if leader.vertices.len() < 2 || placed[at].notes.is_empty() {
            continue;
        }
        let others = all_but(placed, at);
        let now = conflicts(&others.1, &others.0, place.obstacles);
        if now.clear() {
            others.restore(placed, at);
            continue;
        }
        let better = place
            .best_sliding(leader, &others.0)
            .filter(|(met, _, _)| *met < now);
        let (rest, mut mine) = (others.0, others.1);
        if let Some((_, moved, shape)) = better {
            *leader = moved;
            mine = shape;
        }
        *placed = rest;
        placed.insert(at, mine);
    }
}

/// How many rounds of trading note places between crossing leaders: each
/// round looks at every pair once, and a trade can make a crossing with a
/// third that the next round trades away. A bound, so a drawing of hundreds
/// of notes cannot trade for long; the rounds stop as soon as one trades
/// nothing.
const SWAP_ROUNDS: usize = 4;

/// How many rounds of trades, knots put in order and leaders placed again a
/// spread makes at most: each goes on only while the last lowered what the
/// leaders meet, so a bound for a drawing that keeps finding a little.
const IMPROVE_ROUNDS: usize = 4;

/// What the leaders at `members` meet, each of every other placed leader (the
/// other members among them) and of the drawing, summed tier by tier,
/// linework counted: the weight a trade or a reordering of their places is
/// judged by.
fn weight_of(placed: &[Placed], members: &[usize], obstacles: &Obstacles) -> [usize; 4] {
    let mut weight = [0; 4];
    for &at in members {
        let others = placed
            .iter()
            .enumerate()
            .filter(|&(index, _)| index != at)
            .map(|(_, other)| other);
        let met = conflicts(&placed[at], others, obstacles);
        weight[0] += met.notes;
        weight[1] += met.lines;
        weight[2] += met.crossings;
        weight[3] += usize::from(met.linework);
    }
    weight
}

impl Without {
    fn restore(self, placed: &mut Vec<Placed>, at: usize) {
        *placed = self.0;
        placed.insert(at, self.1);
    }
}

fn all_but(placed: &mut Vec<Placed>, at: usize) -> Without {
    let mut rest = std::mem::take(placed);
    let mine = rest.remove(at);
    Without(rest, mine)
}

/// What a search for a note's place measures with.
struct Placing<'a> {
    model: &'a Model,
    scale: f64,
    measure: &'a TextMeasure,
    context: &'a LeaderContext,
    room: SpreadRoom,
    obstacles: &'a Obstacles,
}

impl Placing<'_> {
    /// The first place of the ring around the vertex before the note's that
    /// is clear of `placed` and the drawing, else the one that meets the
    /// least: what it meets, the place and the leader drawn there. None for a
    /// leader with fewer than two vertices.
    fn best(&self, leader: &LeaderGeometry, placed: &[Placed]) -> Option<(Meeting, Point2, Placed)> {
        self.best_skipping(leader, placed, None)
    }

    /// best, against every one of `placed` but the one at `skip`: the leader's own place in
    /// the slice, when it is searched for again where it lies.
    fn best_skipping(
        &self,
        leader: &LeaderGeometry,
        placed: &[Placed],
        skip: Option<usize>,
    ) -> Option<(Meeting, Point2, Placed)> {
        let vertices = leader.vertices.len();
        if vertices < 2 {
            return None;
        }
        let pivot = leader.vertices[vertices - 2];
        let hang = leader.vertices[vertices - 1];
        let own = hang - pivot;
        let distance = own.length();
        let has_own_place = distance > 0.0;
        let heading = if has_own_place {
            own.y.atan2(own.x)
        } else {
            0.25 * std::f64::consts::PI
        };
        let distance = if has_own_place {
            distance
        } else {
            self.room.gap.max(1.0)
        };
        let mut best: Option<(Meeting, Point2, Placed)> = None;
        for (at_reach, reach) in REACHES.iter().enumerate() {
            for (at_turn, turn) in TURNS.iter().enumerate() {
                // The first place is the note's own (REACHES and TURNS start
                // at 1 and 0), taken as it is: worked out again from its
                // angle it can differ in the last bit, and a note with
                // nowhere better to go - one across linework in a drawing
                // full of it - would be counted as moved and make a step.
                let moved = if has_own_place && at_reach == 0 && at_turn == 0 {
                    hang
                } else {
                    let angle = heading + turn.to_radians();
                    pivot + Vec2::new(angle.cos(), angle.sin()) * (distance * reach)
                };
                let mut tried = leader.clone();
                tried.vertices[vertices - 1] = moved;
                let shape = placed_of(
                    self.model,
                    &tried,
                    self.scale,
                    self.measure,
                    self.context,
                    self.room,
                );
                let others = placed
                    .iter()
                    .enumerate()
                    .filter(|&(at, _)| Some(at) != skip)
                    .map(|(_, other)| other);
                let met = conflicts(&shape, others, self.obstacles);
                if best.as_ref().is_none_or(|(least, _, _)| met < *least) {
                    best = Some((met, moved, shape));
                }
                if met.clear() {
                    return best;
                }
            }
        }
        best
    }

    /// best, and with room.slide, when that is not clear and the tip is along
    /// a line or an open polyline, the same search with the tip slid along
    /// it (SLIDES), where its note says what it said: the least met of all,
    /// the place it has first among equals. The whole leader moved, what it
    /// meets and how it is drawn. A junction where some fifteen services meet
    /// has every place near each tip taken by another's note; a run's note
    /// reads the same a little way along it, out of the crowd (2026-12-09).
    fn best_sliding(
        &self,
        leader: &LeaderGeometry,
        placed: &[Placed],
    ) -> Option<(Meeting, LeaderGeometry, Placed)> {
        let (met, end, shape) = self.best(leader, placed)?;
        let mut best = (met, leader.clone(), shape);
        let last = leader.vertices.len() - 1;
        best.1.vertices[last] = end;
        if !self.room.slide
            || met.clear()
            || leader.vertices.len() != 2
            || leader.tip_ref.point != AnchorPoint::Along
        {
            return Some(best);
        }
        let Some(target) = self.model.entities.find(leader.tip_ref.entity) else {
            return Some(best);
        };
        let (Some(length), Some(here)) = (linear_length(target), station_along(target, leader))
        else {
            return Some(best);
        };
        let says = leader_note(self.model, leader, code_properties(), self.context);
        let to_note = leader.vertices[1] - leader.vertices[0];
        for slide in SLIDES {
            let station = here + slide * length;
            if !(station > 0.0 && station < length) {
                continue;
            }
            let Some(reference) = anchor_at_station(target, station) else {
                continue;
            };
            let Some(tip) = resolve_anchor(target, &reference) else {
                continue;
            };
            let mut slid = leader.clone();
            slid.tip_ref.index = reference.index;
            slid.tip_ref.parameter = reference.parameter;
            slid.vertices = vec![tip, tip + to_note];
            if leader_note(self.model, &slid, code_properties(), self.context) != says {
                continue;
            }
            let Some((met, end, shape)) = self.best(&slid, placed) else {
                continue;
            };
            if met < best.0 {
                slid.vertices[1] = end;
                best = (met, slid, shape);
                if met.clear() {
                    break;
                }
            }
        }
        Some(best)
    }

    /// Two leaders whose lines still cross, or one of which runs over the
    /// other's arrowhead, trade note places. For two straight lines that
    /// cross, the two lines from each tip to the other's note are together
    /// shorter (the triangle inequality at the crossing); a trade is kept only
    /// when the pair then meets less, tier by tier, and SWAP_ROUNDS bounds the
    /// rest. A ring search cannot find this in a cluster, where every place
    /// clear of one line crosses another.
    fn trade_pairs(&self, leaders: &mut [LeaderGeometry], placed: &mut [Placed], first: usize) {
        for _ in 0..SWAP_ROUNDS {
            let mut traded = false;
            for i in 0..leaders.len() {
                for j in i + 1..leaders.len() {
                    let (a, b) = (first + i, first + j);
                    if leaders[i].vertices.len() != 2
                        || leaders[j].vertices.len() != 2
                        || placed[a].notes.is_empty()
                        || placed[b].notes.is_empty()
                        || !boxes_meet(&placed[a].extent, &placed[b].extent)
                        || !(lines_cross(&placed[a].line, &placed[b].line)
                            || passes_tip(&placed[a].line, &placed[b].line, placed[b].tip_room)
                            || passes_tip(&placed[b].line, &placed[a].line, placed[a].tip_room))
                    {
                        continue;
                    }
                    let before = weight_of(placed, &[a, b], self.obstacles);
                    let mut ours = leaders[i].clone();
                    let mut theirs = leaders[j].clone();
                    std::mem::swap(&mut ours.vertices[1], &mut theirs.vertices[1]);
                    let old_a = std::mem::replace(
                        &mut placed[a],
                        placed_of(self.model, &ours, self.scale, self.measure, self.context, self.room),
                    );
                    let old_b = std::mem::replace(
                        &mut placed[b],
                        placed_of(self.model, &theirs, self.scale, self.measure, self.context, self.room),
                    );
                    if weight_of(placed, &[a, b], self.obstacles) < before {
                        leaders[i] = ours;
                        leaders[j] = theirs;
                        traded = true;
                    } else {
                        placed[a] = old_a;
                        placed[b] = old_b;
                    }
                }
            }
            if !traded {
                break;
            }
        }
    }

    /// Each knot of straight leaders whose lines still cross one another (the
    /// leaders from `first` in `placed`, joined by crossing) has the notes on
    /// each side of their tips - right of them on the sheet, or left - dealt
    /// out again in their tips' order up the sheet: the highest tip takes the
    /// highest note place, and so on, as a draftsman stacks a junction's notes
    /// beside it so that no two lines cross. The places are the knot's own, so
    /// no note goes anywhere a note was not; the new order is kept only when the
    /// knot then meets less, tier by tier. Pairs traded one at a time could not
    /// reach it where three or more lines cross at one place (2026-12-09: the
    /// field file's junction kept 8 crossings).
    fn order_columns(&self, leaders: &mut [LeaderGeometry], placed: &mut [Placed], first: usize) {
        let (c, s) = (self.room.horizontal.cos(), self.room.horizontal.sin());
        // Along the sheet's horizontal, and up the sheet.
        let sheet = |p: Point2| (p.x * c + p.y * s, -p.x * s + p.y * c);
        let n = leaders.len();
        let straight =
            |i: usize| leaders[i].vertices.len() == 2 && !placed[first + i].notes.is_empty();
        // The knots: leaders joined by a crossing, each found through its root.
        let mut root: Vec<usize> = (0..n).collect();
        fn find(root: &mut [usize], mut i: usize) -> usize {
            while root[i] != i {
                root[i] = root[root[i]];
                i = root[i];
            }
            i
        }
        for i in 0..n {
            for j in i + 1..n {
                let (a, b) = (&placed[first + i], &placed[first + j]);
                if straight(i)
                    && straight(j)
                    && boxes_meet(&a.extent, &b.extent)
                    && (lines_cross(&a.line, &b.line)
                        || passes_tip(&a.line, &b.line, b.tip_room)
                        || passes_tip(&b.line, &a.line, a.tip_room))
                {
                    let (x, y) = (find(&mut root, i), find(&mut root, j));
                    root[x] = y;
                }
            }
        }
        let mut knots: std::collections::BTreeMap<(usize, bool), Vec<usize>> =
            std::collections::BTreeMap::new();
        let roots: Vec<usize> = (0..n).map(|i| find(&mut root, i)).collect();
        for (i, leader) in leaders.iter().enumerate() {
            // A leader that crosses none is in no knot.
            if roots.iter().filter(|&&knot| knot == roots[i]).count() < 2 {
                continue;
            }
            let (tip, end) = (sheet(leader.vertices[0]), sheet(leader.vertices[1]));
            knots.entry((roots[i], end.0 >= tip.0)).or_default().push(i);
        }
        for members in knots.into_values().filter(|members| members.len() > 1) {
            let mut by_tip = members.clone();
            by_tip.sort_by(|&a, &b| {
                sheet(leaders[b].vertices[0]).1.total_cmp(&sheet(leaders[a].vertices[0]).1)
            });
            let mut ends: Vec<Point2> = members.iter().map(|&i| leaders[i].vertices[1]).collect();
            ends.sort_by(|a, b| sheet(*b).1.total_cmp(&sheet(*a).1));
            if by_tip.iter().zip(&ends).all(|(&i, end)| leaders[i].vertices[1] == *end) {
                continue;
            }
            let at: Vec<usize> = members.iter().map(|&i| first + i).collect();
            let before = weight_of(placed, &at, self.obstacles);
            let mut kept: Vec<(usize, LeaderGeometry, Placed)> = Vec::new();
            for (&i, &end) in by_tip.iter().zip(&ends) {
                let mut moved = leaders[i].clone();
                moved.vertices[1] = end;
                let shape = placed_of(
                    self.model,
                    &moved,
                    self.scale,
                    self.measure,
                    self.context,
                    self.room,
                );
                let old = std::mem::replace(&mut placed[first + i], shape);
                kept.push((i, std::mem::replace(&mut leaders[i], moved), old));
            }
            // Each, dealt its new place, searched again round it where it is not clear: a line
            // the new order sends through another's note finds the place beside it, before the
            // knot is judged.
            for &i in &by_tip {
                let others = placed
                    .iter()
                    .enumerate()
                    .filter(|&(index, _)| index != first + i)
                    .map(|(_, other)| other);
                if conflicts(&placed[first + i], others, self.obstacles).clear() {
                    continue;
                }
                if let Some((_, end, shape)) =
                    self.best_skipping(&leaders[i], placed, Some(first + i))
                {
                    leaders[i].vertices[1] = end;
                    placed[first + i] = shape;
                }
            }
            if weight_of(placed, &at, self.obstacles) >= before {
                for (i, leader, shape) in kept {
                    leaders[i] = leader;
                    placed[first + i] = shape;
                }
            }
        }
    }
}

/// How far a tip may slide along its line, as fractions of the line's length
/// from where it is, nearest first and either way: no further than a
/// quarter, so the notes LEADER FOR every= spaces along a main stay in their
/// own stretch of it.
const SLIDES: [f64; 8] = [0.05, -0.05, 0.1, -0.1, 0.15, -0.15, 0.25, -0.25];

/// How far along `target` (a line or a polyline) the leader's tip is, by its
/// anchor's segment and parameter: None for any other kind.
fn station_along(target: &Entity, leader: &LeaderGeometry) -> Option<f64> {
    let reference = &leader.tip_ref;
    match &target.geometry {
        Geometry::Line(line) => Some(reference.parameter * line.start.distance_to(line.end)),
        Geometry::Polyline(polyline) if !polyline.closed => {
            let index = reference.index as usize;
            let v = &polyline.vertices;
            if index + 1 >= v.len() {
                return None;
            }
            let before: f64 = v[..=index].windows(2).map(|pair| pair[0].distance_to(pair[1])).sum();
            Some(before + reference.parameter * v[index].distance_to(v[index + 1]))
        }
        _ => None,
    }
}
/// LEADER SPREAD's edit: the leaders `ids` spread (spread_notes) apart from
/// each other, from every other leader of the drawing and from its words and
/// linework, as ONE command ("SPREAD_LEADERS"), None when no note moves.
pub struct LeaderSpread {
    pub command: Option<CommandPtr>,
    pub count: SpreadCount,
    /// The leaders count.still names, by id.
    pub still: Vec<EntityId>,
}

impl fmt::Debug for LeaderSpread {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LeaderSpread")
            .field(
                "command",
                &self.command.as_ref().map(|command| command.name()),
            )
            .field("count", &self.count)
            .field("still", &self.still)
            .finish()
    }
}

/// `gap_mm` is paper millimetres, at 1 : `scale`; `horizontal` as
/// SpreadRoom::horizontal. Every tip stays where it is.
pub fn spread_leaders(
    model: &Model,
    ids: Vec<EntityId>,
    scale: f64,
    measure: &TextMeasure,
    context: &LeaderContext,
    gap_mm: f64,
    horizontal: f64,
) -> Result<LeaderSpread> {
    spread_leaders_sliding(model, ids, scale, measure, context, gap_mm, horizontal, false)
}

/// spread_leaders, and with `slide` a tip along a line may slide along it
/// (SpreadRoom::slide; LEADER SPREAD slide=on).
#[allow(
    clippy::too_many_arguments,
    reason = "spread_leaders' arguments and the one switch; a struct for one caller would be \
              a second SpreadRoom"
)]
pub fn spread_leaders_sliding(
    model: &Model,
    ids: Vec<EntityId>,
    scale: f64,
    measure: &TextMeasure,
    context: &LeaderContext,
    gap_mm: f64,
    horizontal: f64,
    slide: bool,
) -> Result<LeaderSpread> {
    let mut ids = ids;
    ids.sort_unstable();
    ids.dedup();
    if ids.is_empty() {
        return Err(Error::new(
            ErrorCode::InvalidArgument,
            "no leader to spread",
        ));
    }
    if !(gap_mm.is_finite() && gap_mm >= 0.0) {
        return Err(make_error(
            ErrorCode::InvalidArgument,
            "gap= must be a size of nothing or more",
            format_exact_real(gap_mm),
        ));
    }
    if !(scale > 0.0) {
        return Err(Error::new(
            ErrorCode::InvalidArgument,
            "the annotation scale must be more than nothing",
        ));
    }
    let mut entities = Vec::with_capacity(ids.len());
    for &id in &ids {
        match model.entities.find(id) {
            Some(entity) if matches!(entity.geometry, Geometry::Leader(_)) => {
                entities.push(entity.clone());
            }
            Some(_) => {
                return Err(make_error(
                    ErrorCode::InvalidArgument,
                    "not a leader",
                    format!("id={id}"),
                ));
            }
            None => {
                return Err(make_error(
                    ErrorCode::NotFound,
                    "entity does not exist",
                    format!("id={id}"),
                ));
            }
        }
    }
    let mut fixed = Vec::new();
    model.entities.for_each(|entity| {
        if matches!(entity.geometry, Geometry::Leader(_)) && ids.binary_search(&entity.id).is_err()
        {
            fixed.push(entity.id);
        }
    });
    let mut leaders: Vec<LeaderGeometry> = entities
        .iter()
        .filter_map(|entity| match &entity.geometry {
            Geometry::Leader(leader) => Some(leader.clone()),
            _ => None,
        })
        .collect();
    let room = SpreadRoom {
        gap: annotation_model_size(gap_mm, scale),
        horizontal,
        slide,
    };
    let count = spread_notes(model, &mut leaders, &fixed, scale, measure, context, room);
    // `entities`, and so `leaders`, are in the order of `ids`.
    let still = count.still.iter().map(|&index| ids[index]).collect();
    let mut changes = ChangeSet::default();
    for (mut entity, leader) in entities.into_iter().zip(leaders) {
        if let Geometry::Leader(before) = &entity.geometry
            && *before != leader
        {
            entity.geometry = Geometry::Leader(leader);
            changes.modify.push(entity);
        }
    }
    Ok(LeaderSpread {
        command: if changes.empty() {
            None
        } else {
            Some(Box::new(ChangeSetCommand::new(
                "SPREAD_LEADERS",
                move |_context| Ok(changes.clone()),
                false,
            )))
        },
        count,
        still,
    })
}
