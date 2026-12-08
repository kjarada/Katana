//! Leader notes kept apart (docs/annotation.md, "Keeping notes apart"): LEADER
//! SPREAD and LEADER FOR's spread=on move the note end of each leader whose
//! note would sit on another note or on another leader's line to the first
//! clear place around it, its tip staying where it is.
//!
//! The leaders are taken in order. One whose note is clear of the notes and
//! leader lines placed before it - and of the leaders not being spread, which
//! do not move - stays where it is; one that is not has its last vertex tried
//! on a ring of places around the vertex before it, in sixteen directions
//! starting with its own and at growing distances, and takes the first where
//! its note and its line meet nothing; with none clear it takes the place
//! that meets the fewest and is counted as still overlapping, said, never
//! hidden. Greedy and in a fixed order, so the same drawing spreads the same
//! way every time.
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
use katana_entity::{EntityId, Geometry, LeaderContext, LeaderGeometry, Model};
use katana_geometry::{Box2, Point2, Vec2};

use crate::annotation::drawing::TextMeasure;
use crate::annotation::label_layout::convex_overlap;
use crate::annotation::leader_draw::build_leader_level;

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
    /// are read in (build_leader_level): a sheet's plan's rotation (the sheet
    /// painter turns the view by minus it), 0 for a view that is not turned.
    pub horizontal: f64,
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
    let extent = extent_of(notes.iter().flatten().chain(line.iter()));
    Placed {
        notes,
        line,
        extent,
    }
}

/// What the leader `candidate` meets of `placed`, by leader: how many of
/// them its note lies on the note of, and how many more it otherwise meets -
/// its note on their line, or its line on their note. Ordered so that a note
/// on a note, which hides words, weighs more than any number of lines through
/// notes, which a reader follows past.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Meeting {
    notes: usize,
    lines: usize,
}

impl Meeting {
    fn clear(self) -> bool {
        self.notes == 0 && self.lines == 0
    }
}

fn conflicts(candidate: &Placed, placed: &[Placed]) -> Meeting {
    let mut meeting = Meeting::default();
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
        }
    }
    meeting
}

/// What spreading did: how many leaders were looked at, how many had their
/// note moved, and how many still meet another with nowhere clear to go -
/// of those, how many still lie on another's note (the rest only have a
/// leader line through a note) - and which, by their place in the order
/// given, so that a reply can name them for a person or an agent to move by
/// hand.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpreadCount {
    pub count: usize,
    pub moved: usize,
    pub overlapping: usize,
    pub on_notes: usize,
    pub still: Vec<usize>,
}

/// `leaders` - in the order given - moved apart from each other and from the
/// `fixed` leaders of the model, which stay as they are: each note end
/// (last vertex) at the first clear place of the ring around the vertex
/// before it. A leader with fewer than two vertices or with no note is left
/// as it is.
pub fn spread_notes(
    model: &Model,
    leaders: &mut [LeaderGeometry],
    fixed: &[EntityId],
    scale: f64,
    measure: &TextMeasure,
    context: &LeaderContext,
    room: SpreadRoom,
) -> SpreadCount {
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
    let mut count = SpreadCount {
        count: leaders.len(),
        ..SpreadCount::default()
    };
    for (index, leader) in leaders.iter_mut().enumerate() {
        let here = placed_of(model, leader, scale, measure, context, room);
        let vertices = leader.vertices.len();
        if vertices < 2 || here.notes.is_empty() || conflicts(&here, &placed).clear() {
            placed.push(here);
            continue;
        }
        let pivot = leader.vertices[vertices - 2];
        let hang = leader.vertices[vertices - 1];
        let own = hang - pivot;
        let distance = own.length();
        let heading = if distance > 0.0 {
            own.y.atan2(own.x)
        } else {
            0.25 * std::f64::consts::PI
        };
        let distance = if distance > 0.0 {
            distance
        } else {
            room.gap.max(1.0)
        };
        let mut best: Option<(Meeting, Point2, Placed)> = None;
        let mut clear = false;
        'search: for reach in REACHES {
            for turn in TURNS {
                let angle = heading + turn.to_radians();
                let moved = pivot + Vec2::new(angle.cos(), angle.sin()) * (distance * reach);
                let mut tried = leader.clone();
                tried.vertices[vertices - 1] = moved;
                let shape = placed_of(model, &tried, scale, measure, context, room);
                let met = conflicts(&shape, &placed);
                if best.as_ref().is_none_or(|(least, _, _)| met < *least) {
                    best = Some((met, moved, shape));
                }
                if met.clear() {
                    clear = true;
                    break 'search;
                }
            }
        }
        match best {
            Some((met, moved, shape)) => {
                if moved != hang {
                    leader.vertices[vertices - 1] = moved;
                    count.moved += 1;
                }
                if !clear {
                    count.overlapping += 1;
                    if met.notes > 0 {
                        count.on_notes += 1;
                    }
                    count.still.push(index);
                }
                placed.push(shape);
            }
            None => placed.push(here),
        }
    }
    count
}

/// LEADER SPREAD's edit: the leaders `ids` spread (spread_notes) apart from
/// each other and from every other leader of the drawing, as ONE command
/// ("SPREAD_LEADERS"), None when no note moves.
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
/// SpreadRoom::horizontal.
pub fn spread_leaders(
    model: &Model,
    ids: Vec<EntityId>,
    scale: f64,
    measure: &TextMeasure,
    context: &LeaderContext,
    gap_mm: f64,
    horizontal: f64,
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
