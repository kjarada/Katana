//! tests/cad/annotation/test_leader_scope.cpp: the leader verbs take the one
//! scope and filter grammar (CLAUDE.md 1.1; docs/annotation.md, "Scope and
//! filter"): LEADER LIST, VALUES, SET, FREEZE, DETACH, PROP, ALIGN and FOR and
//! BALLOON FOR and RENUMBER act on ids, or on what [SELECTION | VIEW | DRAWING
//! | AREA | LAYERS] [WHERE ...] takes, and say how many it took. A surface or
//! an alignment a note reads follows its rename and is counted when it goes
//! (the leaders' reading by name, L3).
//!
//! Every expected value is worked out by hand in a comment beside it.
//!
//! Not twinned: LeaderScope.AByteThatIsNotUtf8InAnyNameIsWrittenAsTheReplacementCharacterNotThrown
//! (L4), whose only subject is a byte that is not UTF-8 in a plain-data
//! report: a Rust String cannot hold one (leader_presets.rs says so where the
//! report is declared), so it is an exemption candidate.

use std::sync::Arc;

use katana_cad::ScopeView;
use katana_cad::annotation::command_words::anchor_word;
use katana_cad::annotation::drawing::estimated_measure;
use katana_cad::annotation::leader_draw::build_leader_level;
use katana_cad::annotation::leader_spread::{DEFAULT_GAP_MM, spread_leaders};
use katana_cad::annotation::leader_edit::{
    ReadKind, leader_says, leaders_reading, rename_leader_reads,
};
use katana_cad::annotation::leader_presets::{leader_context, leaders_json, leaders_report};
use katana_core::Result;
use katana_entity::label_text::rename_template_fields;
use katana_entity::{
    AnchorPoint, AnchorRef, ArrowHead, Entity, EntityId, Geometry, PointGeometry, PropertyMap,
    PropertyValue,
};
use katana_geometry::{Box2, Point2, Point3};
use katana_terrain::{NamedSurface, SurfaceStore, TinSurface};

use crate::{Session, leading_number, pt, real_of};

// A point on `layer` (which exists) with its properties.
#[track_caller]
fn point(s: &mut Session, at: Point2, layer: &str, properties: PropertyMap) -> EntityId {
    s.add(Entity {
        geometry: Geometry::Point(PointGeometry { position: at }),
        layer: String::from(layer),
        properties,
        ..Entity::default()
    })
}

// One real property.
fn real(key: &str, value: f64) -> PropertyMap {
    PropertyMap::from([(String::from(key), PropertyValue::Real(value))])
}

// Runs a line that makes one entity and says its id.
#[track_caller]
fn made(s: &mut Session, line: &str) -> EntityId {
    s.run(line);
    s.last()
}

#[track_caller]
fn says(s: &Session, id: EntityId) -> String {
    leader_says(
        s.document.model(),
        &s.leader(id),
        &leader_context(&s.document),
    )
}

// Where leader `id`'s note hangs: its last vertex.
#[track_caller]
fn hang(s: &Session, id: EntityId) -> Point2 {
    match s.leader(id).vertices.last() {
        Some(&at) => at,
        None => panic!("leader {id} has no vertex"),
    }
}

fn first_line(reply: &str) -> &str {
    reply.find('\n').map_or(reply, |at| &reply[..at])
}

// How many pairs of `ids`' notes overlap, each note's extent the axis-aligned
// box of its text boxes as the leader draws them at the drawing's scale.
// Independent of LEADER SPREAD's own test (convex polygons grown by a gap):
// a plain box overlap, so a spread that only satisfied itself would fail here.
fn overlapping_notes(s: &Session, ids: &[EntityId]) -> usize {
    overlapping_notes_read(s, ids, 0.0)
}

// The axis-aligned box of leader `id`'s note as it is drawn at the drawing's scale for a view
// whose sheet's horizontal is the model direction `horizontal`.
fn note_box(s: &Session, id: EntityId, horizontal: f64) -> Box2 {
    let drawing = build_leader_level(
        s.document.model(),
        &s.leader(id),
        s.document.annotation_scale(),
        &estimated_measure(),
        &leader_context(&s.document),
        horizontal,
    );
    let mut extent = Box2::default();
    for corner in drawing.text_boxes.iter().flatten() {
        extent.expand(*corner);
    }
    extent
}

// Whether two boxes overlap by more than touching.
fn boxes_overlap(a: &Box2, b: &Box2) -> bool {
    a.min.x < b.max.x && b.min.x < a.max.x && a.min.y < b.max.y && b.min.y < a.max.y
}

// As overlapping_notes, the notes drawn for a view whose sheet's horizontal is the model
// direction `horizontal` (a turn of a quarter keeps their boxes square to the axes, so the box
// test stays exact).
fn overlapping_notes_read(s: &Session, ids: &[EntityId], horizontal: f64) -> usize {
    let boxes: Vec<Box2> = ids.iter().map(|&id| note_box(s, id, horizontal)).collect();
    let mut pairs = 0;
    for (at, a) in boxes.iter().enumerate() {
        for b in &boxes[at + 1..] {
            if boxes_overlap(a, b) {
                pairs += 1;
            }
        }
    }
    pairs
}

// Whether the segment a-b crosses the box (either end inside, or an edge crossed): what a note
// lying across a line is, worked out apart from LEADER SPREAD's own polygon test.
fn segment_meets_box(a: Point2, b: Point2, area: &Box2) -> bool {
    let inside = |p: Point2| {
        area.min.x < p.x && p.x < area.max.x && area.min.y < p.y && p.y < area.max.y
    };
    if inside(a) || inside(b) {
        return true;
    }
    // Clipped against the box's slabs (Liang-Barsky): any length left inside is a crossing.
    let (mut enter, mut leave) = (0.0_f64, 1.0_f64);
    for (start, run, low, high) in [
        (a.x, b.x - a.x, area.min.x, area.max.x),
        (a.y, b.y - a.y, area.min.y, area.max.y),
    ] {
        if run == 0.0 {
            if start <= low || high <= start {
                return false;
            }
            continue;
        }
        let (t0, t1) = ((low - start) / run, (high - start) / run);
        enter = enter.max(t0.min(t1));
        leave = leave.min(t0.max(t1));
    }
    enter < leave
}

// The ids of the "id=N ..." lines of a LEADER LIST reply, in the order given.
fn listed_ids(reply: &str) -> Vec<EntityId> {
    reply
        .lines()
        .filter_map(|line| line.strip_prefix("id="))
        .map(leading_number)
        .collect()
}

fn count_lines_starting(reply: &str, prefix: &str) -> usize {
    reply
        .lines()
        .filter(|line| line.starts_with(prefix))
        .count()
}

// Two pits and five leaders on three layers:
//
//   layer 0      p1 (0, 0) invert 1.5       p2 (50, 50) invert 2.5
//   layer notes  a1 smart, tip on p1, note hangs at (5, 5)
//                a2 smart, tip on p2, note hangs at (55, 55)
//                a4 smart, tip on p1, note hangs at (6, 6)
//                b1 plain, tip on nothing, (100, 100) to (110, 110)
//   layer other  a3 smart, tip on p1, note hangs at (-5, -5)
//
// Every smart note is "IL {prop.invert:.2f}": 1.50 on p1, 2.50 on p2.
struct Pits {
    s: Session,
    p1: EntityId,
    p2: EntityId,
    a1: EntityId,
    a2: EntityId,
    a3: EntityId,
    a4: EntityId,
    b1: EntityId,
}

impl Pits {
    #[track_caller]
    fn new() -> Self {
        let mut s = Session::default();
        s.run("LAYER NEW notes");
        s.run("LAYER NEW other");
        let p1 = point(&mut s, pt(0.0, 0.0), "0", real("invert", 1.5));
        let p2 = point(&mut s, pt(50.0, 50.0), "0", real("invert", 2.5));
        s.run("LAYER SET notes");
        let note = " template=\"IL {prop.invert:.2f}\"";
        let a1 = made(&mut s, &(format!("LEADER #{p1} 5,5") + note));
        let a2 = made(&mut s, &(format!("LEADER #{p2} 55,55") + note));
        let a4 = made(&mut s, &(format!("LEADER #{p1} 6,6") + note));
        let b1 = made(&mut s, "LEADER 100,100 110,110 text=plain");
        s.run("LAYER SET other");
        let a3 = made(&mut s, &(format!("LEADER #{p1} -5,-5") + note));
        s.run("LAYER SET 0");
        Self {
            s,
            p1,
            p2,
            a1,
            a2,
            a3,
            a4,
            b1,
        }
    }
}

// Points with a level on layer plan (q1, q2) and on layer other (q3). No case
// reads q2, so it is made and not kept.
struct Levels {
    s: Session,
    q1: EntityId,
    q3: EntityId,
}

impl Levels {
    #[track_caller]
    fn new() -> Self {
        let mut s = Session::default();
        s.run("LAYER NEW plan");
        s.run("LAYER NEW other");
        let q1 = point(&mut s, pt(0.0, 0.0), "plan", real("elevation", 25.0));
        point(&mut s, pt(10.0, 0.0), "plan", real("elevation", 30.0));
        let q3 = point(&mut s, pt(20.0, 0.0), "other", real("elevation", 40.0));
        Self { s, q1, q3 }
    }
}

#[track_caller]
fn plane(z0: f64, ax: f64, ay: f64) -> Arc<TinSurface> {
    let z = |x: f64, y: f64| z0 + ax * x + ay * y;
    let tin = TinSurface::create(
        vec![
            Point3::new(0.0, 0.0, z(0.0, 0.0)),
            Point3::new(100.0, 0.0, z(100.0, 0.0)),
            Point3::new(100.0, 100.0, z(100.0, 100.0)),
            Point3::new(0.0, 100.0, z(0.0, 100.0)),
        ],
        vec![[0, 1, 2], [0, 2, 3]],
        Vec::new(),
    );
    match tin {
        Ok(surface) => Arc::new(surface),
        Err(error) => panic!("{}", error.describe()),
    }
}

// The plane z = 10 + 0.1 x + 0.2 y, named "ground": 21 at (30, 40), by hand
// 10 + 3 + 8. A point at RL 25 there is 4 above it.
struct Ground {
    s: Session,
    pit: EntityId,
}

impl Ground {
    #[track_caller]
    fn new() -> Self {
        let mut s = Session::default();
        let entry = NamedSurface {
            name: String::from("ground"),
            surface: Some(plane(10.0, 0.1, 0.2)),
            source: String::from("test plane"),
            visible: true,
            ..NamedSurface::default()
        };
        let mut store = SurfaceStore::new();
        assert!(store.add(entry).is_ok());
        assert!(s.document.set_surfaces(store, "TEST_SURFACES").is_ok());
        s.run("LAYER NEW notes");
        let pit = point(&mut s, pt(30.0, 40.0), "0", real("elevation", 25.0));
        Self { s, pit }
    }
}

fn anchor(entity: EntityId, point: AnchorPoint, index: u32, parameter: f64) -> AnchorRef {
    AnchorRef {
        entity,
        point,
        index,
        parameter,
    }
}

mod leader_scope {
    use super::*;

    // ---- reading: LIST and VALUES ---------------------------------------------------------------

    #[test]
    fn list_takes_the_leaders_of_a_layer_and_says_how_many_matched() {
        let Pits {
            mut s,
            a1,
            a2,
            a3,
            a4,
            b1,
            ..
        } = Pits::new();
        let reply = s.run("LEADER LIST LAYERS notes");
        // notes holds a1, a2, a4 and b1: four. The other layer's a3 is not.
        assert_eq!(
            first_line(&reply),
            "scope=layers layers=notes sublayers=yes matched=4",
            "{reply}"
        );
        assert_eq!(listed_ids(&reply), [a1, a2, a4, b1], "{reply}");
        // The whole drawing: five leaders, and the points are not among them.
        let all = s.run("LEADER LIST DRAWING");
        assert_eq!(first_line(&all), "scope=drawing matched=5", "{all}");
        assert_eq!(listed_ids(&all).len(), 5);
        // Ids still name them, and carry no scope record.
        let named = s.run(&format!("LEADER LIST {a2} {a3}"));
        assert_eq!(listed_ids(&named), [a2, a3], "{named}");
        assert!(!named.contains("scope="), "{named}");
        // And a bare LIST is every leader, as it always was.
        assert_eq!(listed_ids(&s.run("LEADER LIST")).len(), 5);
    }

    #[test]
    fn list_takes_a_where_filter_and_an_area_and_the_selection() {
        let Pits {
            mut s,
            p1,
            a1,
            a2,
            a3,
            a4,
            b1,
            ..
        } = Pits::new();
        // Only the smart notes on notes: WHERE LAYER= is the filter's, on the
        // leader's own layer.
        let on_notes = s.run("LEADER LIST DRAWING WHERE LAYER=notes");
        assert_eq!(listed_ids(&on_notes), [a1, a2, a4, b1], "{on_notes}");
        assert!(first_line(&on_notes).contains("matched=4"), "{on_notes}");
        // AREA -1,-1,30,30 overlaps the boxes of a1 (0,0)-(5,5), a4 (0,0)-(6,6)
        // and a3 (-5,-5)-(0,0), and not a2 (50,50)-(55,55) or b1 (100,100)-
        // (110,110). Listed in id order: a3 was made after a4.
        let area = s.run("LEADER LIST AREA -1,-1,30,30");
        assert_eq!(
            first_line(&area),
            "scope=area area=-1,-1,30,30 matched=3",
            "{area}"
        );
        assert_eq!(listed_ids(&area), [a1, a4, a3], "{area}");
        // The selection: only the leader selected.
        s.run(&format!("SELECT {a2}"));
        let selected = s.run("LEADER LIST SELECTION");
        assert_eq!(
            first_line(&selected),
            "scope=selection matched=1",
            "{selected}"
        );
        assert_eq!(listed_ids(&selected), [a2]);
        // The selection of a point, which is no leader, takes no leader: said,
        // not refused.
        s.run(&format!("SELECT {p1}"));
        let none = s.run("LEADER LIST SELECTION");
        assert_eq!(none, "scope=selection matched=0");
    }

    #[test]
    fn a_scope_that_takes_no_leader_lists_none_and_never_all() {
        let Pits { mut s, .. } = Pits::new();
        // The trap: a list of ids that is empty means "all" to leaders_json,
        // and a scope that took nothing must not become that.
        let text = s.run("LEADER LIST DRAWING WHERE TYPE=point");
        assert!(text.contains("matched=0"), "{text}");
        assert!(listed_ids(&text).is_empty(), "{text}");
        let json = s.run("LEADER LIST DRAWING WHERE TYPE=point JSON");
        assert!(json.contains("\"leaders\": []"), "{json}");
        assert!(json.contains("\"matched\": 0"), "{json}");
        // JSON before or after the scope reads the same, and says the scope.
        let after = s.run("LEADER LIST LAYERS notes JSON");
        let before = s.run("LEADER LIST JSON LAYERS notes");
        assert_eq!(after, before);
        assert!(after.contains("\"matched\": 4"), "{after}");
        assert!(
            after.contains("\"record\": \"scope=layers layers=notes sublayers=yes matched=4\""),
            "{after}"
        );
        // Four leaders, each with an "id" member; the presets have "name".
        assert_eq!(after.matches("\"id\":").count(), 4);
        // With no scope the JSON has none.
        assert!(!s.run("LEADER LIST JSON").contains("\"scope\""));
    }

    #[test]
    fn ids_and_a_scope_together_are_refused_and_nothing_is_guessed() {
        let Pits { mut s, p1, a1, .. } = Pits::new();
        assert!(
            s.refusal(&format!("LEADER LIST {a1} DRAWING"))
                .contains("by id or by a scope")
        );
        assert!(
            s.refusal(&format!("LEADER FREEZE {a1} LAYERS notes"))
                .contains("by id or by a scope")
        );
        assert!(
            s.refusal(&format!("LEADER FOR {p1} DRAWING"))
                .contains("by id or by a scope")
        );
        // Two scopes, a layer that is not there, a view with no window.
        assert!(
            s.refusal("LEADER LIST DRAWING SELECTION")
                .contains("one scope")
        );
        assert!(
            s.refusal("LEADER LIST LAYERS nowhere")
                .contains("layer does not exist")
        );
        assert!(s.refusal("LEADER LIST VIEW").contains("AREA"));
        // A word after the scope that is not the verb's.
        assert!(
            s.refusal("LEADER FREEZE DRAWING WHERE LAYER=notes banana")
                .contains("banana")
        );
    }

    #[test]
    fn view_is_the_windows_plan_view_with_its_own_hidden_layers() {
        let Pits {
            mut s,
            a1,
            a2,
            a4,
            b1,
            ..
        } = Pits::new();
        s.interpreter
            .set_scope_context(Some(Box::new(|_id: Option<u32>| -> Result<ScopeView> {
                let mut view = ScopeView {
                    id: 7,
                    area: Some(Box2::new(pt(-1.0, -1.0), pt(30.0, 30.0))),
                    ..ScopeView::default()
                };
                view.layers.hide("other");
                Ok(view)
            })));
        // In the box: a1, a3 and a4 as above; the view hides "other", so not a3.
        let reply = s.run("LEADER LIST VIEW");
        assert_eq!(
            first_line(&reply),
            "scope=view view=7 area=-1,-1,30,30 matched=2",
            "{reply}"
        );
        assert_eq!(listed_ids(&reply), [a1, a4], "{reply}");
        // Without its area: everything it draws - a1, a2, a4, b1.
        let extents = s.run("LEADER LIST VIEW EXTENTS");
        assert_eq!(listed_ids(&extents), [a1, a2, a4, b1], "{extents}");
    }

    #[test]
    fn values_lists_the_block_of_each_leader_on_an_entity_and_counts_the_rest() {
        let Pits {
            mut s,
            p1,
            p2,
            a1,
            a2,
            ..
        } = Pits::new();
        let reply = s.run("LEADER VALUES LAYERS notes");
        // a1, a2 and a4 are on a pit; b1 is on nothing, so it has no values.
        assert_eq!(
            first_line(&reply),
            "scope=layers layers=notes sublayers=yes matched=4 skipped=1",
            "{reply}"
        );
        assert_eq!(count_lines_starting(&reply, "leader="), 3, "{reply}");
        assert!(
            reply.contains(&format!("leader={a1} target={p1} type=Point")),
            "{reply}"
        );
        assert!(
            reply.contains(&format!("leader={a2} target={p2} type=Point")),
            "{reply}"
        );
        assert!(reply.contains("value=prop.invert"), "{reply}");
        // One leader by id is what it was: no scope record.
        let one = s.run(&format!("LEADER VALUES {a1}"));
        assert!(!one.contains("scope="), "{one}");
        assert!(one.contains(&format!("leader={a1}")), "{one}");
    }

    // ---- editing: SET, FREEZE, DETACH, PROP, ALIGN ------------------------------------------------

    #[test]
    fn set_changes_the_leaders_a_scope_takes_in_one_step_and_no_others() {
        let Pits {
            mut s,
            a1,
            a2,
            a3,
            a4,
            b1,
            ..
        } = Pits::new();
        let before = s.leader(a3).arrow;
        let steps = s.steps();
        let reply = s.run("LEADER SET LAYERS notes arrow=dot");
        assert_eq!(
            first_line(&reply),
            "scope=layers layers=notes sublayers=yes matched=4",
            "{reply}"
        );
        assert!(reply.contains("updated leaders=4"), "{reply}");
        for leader in [a1, a2, a4, b1] {
            assert_eq!(s.leader(leader).arrow, ArrowHead::Dot, "{leader}");
        }
        assert_eq!(s.leader(a3).arrow, before, "a3 is on another layer");
        assert_eq!(s.steps(), steps + 1, "four leaders, one step");
        s.run("UNDO");
        assert_eq!(s.leader(a1).arrow, before);
    }

    #[test]
    fn a_where_key_after_where_is_the_condition_and_not_the_verbs_own_option() {
        let Pits {
            mut s, a1, a3, b1, ..
        } = Pits::new();
        let steps = s.steps();
        // text= before WHERE would be the new note; after it, TEXT= is the
        // filter's - which only a text entity can pass - so nothing matches and
        // no leader's note changes.
        let reply = s.run("LEADER SET DRAWING arrow=tick WHERE TEXT=zzz");
        assert!(reply.contains("matched=0"), "{reply}");
        assert!(reply.contains("updated leaders=0"), "{reply}");
        assert_eq!(s.steps(), steps);
        assert_eq!(says(&s, a1), "IL 1.50");
        // The option BEFORE WHERE is the note: every leader on notes, "NEW".
        let noted = s.run("LEADER SET DRAWING text=NEW WHERE LAYER=notes");
        assert!(noted.contains("updated leaders=4"), "{noted}");
        assert_eq!(says(&s, a1), "NEW");
        assert_eq!(says(&s, b1), "NEW");
        assert_eq!(says(&s, a3), "IL 1.50", "a3 is not on notes");
    }

    #[test]
    fn freeze_and_detach_take_a_scope_and_an_empty_one_is_said_not_refused() {
        let Pits {
            mut s, a1, a2, a3, ..
        } = Pits::new();
        let steps = s.steps();
        let frozen = s.run("LEADER FREEZE LAYERS notes");
        // The smart notes among the four: a1, a2 and a4. b1 is plain already.
        assert_eq!(
            frozen,
            "scope=layers layers=notes sublayers=yes matched=4\nfrozen leaders=3"
        );
        assert!(!s.leader(a1).fields);
        assert_eq!(s.leader(a1).text, "IL 1.50");
        assert_eq!(s.leader(a2).text, "IL 2.50");
        assert!(s.leader(a3).fields, "a3 is on another layer");
        assert_eq!(s.steps(), steps + 1);
        s.run("UNDO");
        assert!(s.leader(a1).fields);

        let detached = s.run("LEADER DETACH LAYERS notes");
        // a1, a2 and a4 let go (three), each frozen first; b1 has no tip.
        assert_eq!(
            detached,
            "scope=layers layers=notes sublayers=yes matched=4\ndetached leaders=3 frozen=3"
        );
        assert!(!s.leader(a2).tip_ref.associated());
        assert!(s.leader(a3).tip_ref.associated());

        let before = s.steps();
        let none = s.run("LEADER FREEZE DRAWING WHERE LAYER=nowhere*");
        assert!(none.contains("matched=0"), "{none}");
        assert!(none.contains("frozen leaders=0"), "{none}");
        assert_eq!(s.steps(), before, "nothing taken, no step");
    }

    #[test]
    fn an_edit_of_the_selection_with_no_leader_selected_still_tells_you_to_select_first() {
        let Pits { mut s, p1, a2, .. } = Pits::new();
        assert!(
            s.refusal("LEADER FREEZE SELECTION")
                .contains("no leader is selected")
        );
        s.run(&format!("SELECT {p1}"));
        assert!(
            s.refusal("LEADER SET SELECTION arrow=dot")
                .contains("no leader is selected")
        );
        s.run(&format!("SELECT {a2}"));
        let reply = s.run("LEADER FREEZE SELECTION");
        assert_eq!(reply, "scope=selection matched=1\nfrozen leaders=1");
    }

    #[test]
    fn prop_sets_the_attribute_on_the_entity_each_leader_is_on_once_and_counts_the_skipped() {
        let Pits {
            mut s,
            p1,
            p2,
            a2,
            a3,
            ..
        } = Pits::new();
        let steps = s.steps();
        let reply = s.run("LEADER PROP LAYERS notes SET invert 9.5 real");
        // a1 and a4 are on p1, a2 on p2: two entities. b1 is on nothing: skipped.
        assert_eq!(
            first_line(&reply),
            "scope=layers layers=notes sublayers=yes matched=4 entities=2 skipped=1",
            "{reply}"
        );
        assert_eq!(count_lines_starting(&reply, "leader="), 3, "{reply}");
        let invert = |s: &Session, pit: EntityId| real_of(s.entity(pit).properties.get("invert"));
        assert_eq!(invert(&s, p1), 9.5);
        assert_eq!(invert(&s, p2), 9.5);
        assert_eq!(says(&s, a2), "IL 9.50");
        assert_eq!(says(&s, a3), "IL 9.50", "a3 reads p1 too");
        assert_eq!(s.steps(), steps + 1, "two entities, one step");

        s.run("LEADER PROP LAYERS notes DELETE invert");
        assert!(!s.entity(p1).properties.contains_key("invert"));
        assert!(!s.entity(p2).properties.contains_key("invert"));

        // One leader by id: the reply it always was.
        let Pits {
            s: mut t,
            p1: t_p1,
            a1: t_a1,
            ..
        } = Pits::new();
        let one = t.run(&format!("LEADER PROP {t_a1} SET invert 7 real"));
        assert!(!one.contains("scope="), "{one}");
        assert!(
            one.contains(&format!("leader={t_a1} target={t_p1} property=invert")),
            "{one}"
        );
    }

    #[test]
    fn prop_over_leaders_with_no_entity_to_set_it_on_is_refused_with_the_single_leaders_reason() {
        let Pits { mut s, b1, .. } = Pits::new();
        s.run(&format!("SELECT {b1}"));
        let single = s.refusal(&format!("LEADER PROP {b1} SET x 1 real"));
        assert!(single.contains("tip is on no entity"), "{single}");
        // The scope of that one plain leader says the same, and sets nothing.
        let steps = s.steps();
        let scoped = s.refusal("LEADER PROP SELECTION SET x 1 real");
        assert!(scoped.contains("tip is on no entity"), "{scoped}");
        assert_eq!(s.steps(), steps);
    }

    #[test]
    fn align_puts_the_notes_of_a_scope_in_a_column_and_leaves_the_others() {
        let Pits {
            mut s,
            a1,
            a2,
            a3,
            a4,
            b1,
            ..
        } = Pits::new();
        let reply = s.run("LEADER ALIGN LAYERS notes x=70");
        // Four notes hang at (5,5), (55,55), (6,6) and (110,110): each moves to
        // x = 70 and keeps its y.
        assert_eq!(
            reply,
            "scope=layers layers=notes sublayers=yes matched=4\naligned leaders=4 x=70"
        );
        assert_eq!(hang(&s, a1), pt(70.0, 5.0));
        assert_eq!(hang(&s, a2), pt(70.0, 55.0));
        assert_eq!(hang(&s, a4), pt(70.0, 6.0));
        assert_eq!(hang(&s, b1), pt(70.0, 110.0));
        assert_eq!(hang(&s, a3), pt(-5.0, -5.0), "another layer");
    }

    // ---- making: FOR ------------------------------------------------------------------------------

    #[test]
    fn for_makes_a_leader_to_each_entity_a_scope_takes_in_one_step() {
        let Levels { mut s, q1, .. } = Levels::new();
        let steps = s.steps();
        let reply = s.run("LEADER FOR LAYERS plan preset=level");
        // q1 and q2 are on plan; q3 is not.
        assert_eq!(
            first_line(&reply),
            "scope=layers layers=plan sublayers=yes matched=2",
            "{reply}"
        );
        let ids = s.document.last_created_entities();
        assert_eq!(ids.len(), 2);
        assert!(
            reply.contains(&format!(
                "created leaders=2 ids={},{} skipped=0 preset=level",
                ids[0], ids[1]
            )),
            "{reply}"
        );
        assert_eq!(says(&s, ids[0]), "RL 25.000");
        assert_eq!(says(&s, ids[1]), "RL 30.000");
        assert_eq!(s.leader(ids[0]).tip_ref.entity, q1);
        assert_eq!(s.steps(), steps + 1);
        s.run("UNDO");
        assert_eq!(s.steps(), steps);
    }

    #[test]
    fn for_takes_a_where_filter_after_its_own_options_and_an_area() {
        let Levels { mut s, .. } = Levels::new();
        // The levels of every point in the drawing: the three. `preset` is no
        // WHERE key, so it stays the verb's after WHERE.
        let all = s.run("LEADER FOR DRAWING WHERE TYPE=point preset=level");
        assert!(first_line(&all).contains("matched=3"), "{all}");
        assert_eq!(s.document.last_created_entities().len(), 3);
        // text= before WHERE is the note, LAYER= after it the filter: "NOTE" on
        // the two points of plan - and none on other.
        let Levels { s: mut t, .. } = Levels::new();
        let noted = t.run("LEADER FOR DRAWING text=NOTE WHERE TYPE=point LAYER=plan");
        assert!(first_line(&noted).contains("matched=2"), "{noted}");
        let created = t.document.last_created_entities();
        assert_eq!(created.len(), 2);
        assert_eq!(says(&t, created[0]), "NOTE");
        // AREA -1,-1,11,1: q1 at (0,0) and q2 at (10,0) are inside, q3 at (20,0)
        // is not.
        let Levels { s: mut u, .. } = Levels::new();
        let area = u.run("LEADER FOR AREA -1,-1,11,1 preset=level");
        assert!(
            first_line(&area).contains("scope=area area=-1,-1,11,1 matched=2"),
            "{area}"
        );
    }

    #[test]
    fn for_reports_a_scope_that_takes_nothing_and_refuses_an_empty_selection() {
        let Levels { mut s, q3, .. } = Levels::new();
        let steps = s.steps();
        let none = s.run("LEADER FOR LAYERS plan WHERE TYPE=circle preset=level");
        assert!(first_line(&none).contains("matched=0"), "{none}");
        assert!(
            none.contains("created leaders=0 ids= skipped=0 preset=level"),
            "{none}"
        );
        assert_eq!(s.steps(), steps);
        assert!(
            s.refusal("LEADER FOR SELECTION preset=level")
                .contains("nothing is selected")
        );
        assert!(s.refusal("LEADER FOR VIEW preset=level").contains("AREA"));
        // The selection still works as it did.
        s.run(&format!("SELECT {q3}"));
        let one = s.run("LEADER FOR SELECTION preset=level");
        assert_eq!(first_line(&one), "scope=selection matched=1", "{one}");
        assert_eq!(says(&s, s.last()), "RL 40.000");
    }

    #[test]
    fn attributes_lists_every_value_a_template_can_name_across_a_scope_with_counts() {
        let mut s = Session::default();
        let a = point(&mut s, pt(0.0, 0.0), "0", real("invert", 10.25));
        point(
            &mut s,
            pt(10.0, 0.0),
            "0",
            PropertyMap::from([
                (String::from("invert"), PropertyValue::Real(9.5)),
                (
                    String::from("material"),
                    PropertyValue::Text(String::from("PVC")),
                ),
            ]),
        );
        point(&mut s, pt(20.0, 0.0), "0", PropertyMap::new());
        let steps = s.steps();
        let reply = s.run("LEADER ATTRIBUTES DRAWING");
        assert!(first_line(&reply).contains("matched=3"), "{reply}");
        assert!(
            reply.contains("attributes entities=3 read=3 offered=3"),
            "{reply}"
        );
        // invert on two of the three, the first one's 10.25 in a number's own
        // three decimals; material on one; an id on every one, a's the example.
        assert!(
            reply.contains("value name=prop.invert entities=2 example=10.250"),
            "{reply}"
        );
        assert!(
            reply.contains("value name=prop.material entities=1 example=PVC"),
            "{reply}"
        );
        assert!(
            reply.contains(&format!("value name=id entities=3 example={a}")),
            "{reply}"
        );
        assert_eq!(s.steps(), steps, "nothing is made");
        // Named by id there is no scope record.
        let one = s.run(&format!("LEADER ATTRIBUTES {a}"));
        assert!(
            one.starts_with("attributes entities=1 read=1 offered=1"),
            "{one}"
        );
        assert!(
            s.refusal("LEADER ATTRIBUTES")
                .contains("usage: LEADER ATTRIBUTES")
        );
    }

    #[test]
    fn every_puts_leaders_evenly_along_a_long_line_and_minlength_skips_a_stub() {
        let mut s = Session::default();
        // A main 200 m long, round a corner, and a 2 m stub.
        s.run("PLINE 0,0 100,0 100,100");
        let main = s.last();
        s.run("PLINE 0,10 2,10");
        let stub = s.last();
        // 200 / 80 = 2.5, rounded to 3: at 200/6, 300/6 and 500/6 of the way.
        let made = s.run(&format!("LEADER FOR {main} {stub} text=MAIN every=80 minlength=5"));
        assert!(made.contains("created leaders=3 "), "{made}");
        assert!(made.contains("skipped=1"), "{made}");
        let ids = s.document.last_created_entities();
        let tips: Vec<Point2> = ids.iter().map(|&id| s.leader(id).vertices[0]).collect();
        let expected = [pt(100.0 / 3.0, 0.0), pt(100.0, 0.0), pt(100.0, 200.0 / 3.0)];
        for (tip, want) in tips.iter().zip(expected) {
            assert!(tip.distance_to(want) < 1e-9, "{tip:?} is not {want:?}");
        }
        // Shorter than every=, still one, halfway; the preview says why the stub has none.
        let preview = s.run(&format!("LEADER FOR {main} {stub} text=MAIN every=500 minlength=5 PREVIEW"));
        assert!(preview.contains("preview leaders=1 skipped=1"), "{preview}");
        assert!(preview.contains("shorter than minlength=5"), "{preview}");
        assert!(s.refusal(&format!("LEADER FOR {main} text=MAIN every=0")).contains("every="));
    }

    #[test]
    fn repeat_skips_a_note_saying_what_one_made_near_it_says_and_preview_agrees() {
        let mut s = Session::default();
        // One service split in three runs, each noted alike, the last 60 m on.
        s.run("PLINE 0,0 10,0");
        let a = s.last();
        s.run("PLINE 10,0 20,0");
        let b = s.last();
        s.run("PLINE 70,0 80,0");
        let c = s.last();
        let line = format!("LEADER FOR {a} {b} {c} text=MAIN repeat=30");
        // b's tip is 10 m from a's: skipped; c's is 70 m off: made.
        let preview = s.run(&format!("{line} PREVIEW"));
        assert!(preview.contains("preview leaders=2 skipped=1"), "{preview}");
        assert!(preview.contains("within repeat=30"), "{preview}");
        let made = s.run(&line);
        assert!(made.contains("created leaders=2 "), "{made}");
        let tips: Vec<Point2> = s
            .document
            .last_created_entities()
            .iter()
            .map(|&id| s.leader(id).vertices[0])
            .collect();
        assert_eq!(tips, [pt(5.0, 0.0), pt(75.0, 0.0)]);
        assert!(s.refusal(&format!("LEADER FOR {a} text=MAIN repeat=-1")).contains("repeat="));
    }

    #[test]
    fn for_preview_says_what_each_would_say_makes_nothing_and_make_agrees() {
        let mut s = Session::default();
        let a = point(&mut s, pt(0.0, 0.0), "0", real("invert", 10.25));
        let b = point(&mut s, pt(10.0, 0.0), "0", real("invert", 9.5));
        let c = point(&mut s, pt(20.0, 0.0), "0", PropertyMap::new());
        let steps = s.steps();
        let count = s.document.model().entities.size();
        let line = "LEADER FOR DRAWING template=\"IL {prop.invert:.2f}\"";
        let reply = s.run(&format!("{line} PREVIEW"));
        assert!(first_line(&reply).contains("matched=3"), "{reply}");
        assert!(reply.contains("preview leaders=2 skipped=1"), "{reply}");
        assert!(
            reply.contains(&format!("would target={a} type=Point says=\"IL 10.25\"")),
            "{reply}"
        );
        assert!(
            reply.contains(&format!("would target={b} type=Point says=\"IL 9.50\"")),
            "{reply}"
        );
        // c has no invert: its line would say nothing, so it gets no leader.
        let skip = reply
            .lines()
            .find(|line| line.starts_with(&format!("skip target={c} type=Point why=")))
            .unwrap_or_else(|| panic!("c is skipped: {reply}"));
        assert!(skip.contains("no prop.invert"), "{skip}");
        assert_eq!(s.steps(), steps, "a preview is no step");
        assert_eq!(
            s.document.model().entities.size(),
            count,
            "and makes nothing"
        );

        // Made, it makes what it previewed.
        let made = s.run(line);
        assert!(made.contains("created leaders=2"), "{made}");
        let ids = s.document.last_created_entities();
        assert_eq!(says(&s, ids[0]), "IL 10.25");
        assert_eq!(says(&s, ids[1]), "IL 9.50");

        // The word after LAYERS names a layer, even one called preview.
        s.run("LAYER NEW preview");
        point(&mut s, pt(30.0, 0.0), "preview", real("invert", 8.0));
        let layer = s.run("LEADER FOR LAYERS preview template=\"IL {prop.invert:.2f}\"");
        assert!(layer.contains("created leaders=1"), "{layer}");
        assert_eq!(says(&s, s.last()), "IL 8.00");
    }

    #[test]
    fn slide_moves_a_tip_along_its_line_out_of_a_crowd_where_its_note_says_the_same() {
        let mut s = Session::default();
        s.run("PLINE 0,0 100,0");
        let main = s.last();
        // Lines every half metre across the middle of the main, x 30 to 70: a note anywhere
        // the ring reaches from the main's midpoint lies across them.
        for k in 0..=80 {
            let x = 30.0 + 0.5 * f64::from(k);
            s.run(&format!("PLINE {x},-40 {x},40"));
        }
        s.run(&format!("LEADER FOR {main} text=MAIN length=1"));
        let leader = s.last();
        assert_eq!(s.leader(leader).vertices[0], pt(50.0, 0.0), "the premise: halfway");
        let kept = s.run(&format!("LEADER SPREAD {leader}"));
        assert!(kept.contains("online=1"), "{kept}");
        assert_eq!(s.leader(leader).vertices[0], pt(50.0, 0.0), "without slide= the tip stays");

        let slid = s.run(&format!("LEADER SPREAD {leader} slide=on"));
        assert!(slid.contains("moved=1"), "{slid}");
        assert!(slid.contains("online=0"), "{slid}");
        let tip = s.leader(leader).vertices[0];
        assert!(tip.y.abs() < 1e-9 && (25.0..=75.0).contains(&tip.x) && tip.x != 50.0, "{tip:?}");
        assert_eq!(s.leader(leader).text, "MAIN");
        assert!(s.leader(leader).tip_ref.associated(), "the tip still follows the main");
        assert!(s.refusal(&format!("LEADER SPREAD {leader} slide=maybe")).contains("slide"));
    }

    #[test]
    fn a_column_of_notes_set_against_its_tips_order_is_uncrossed_and_the_tips_stay() {
        let mut s = Session::default();
        // Six tips up a line 4 m apart and their notes in a column 40 m off in the reverse
        // order: every line runs through (20, 10), each crossing the other five.
        let mut ids = Vec::new();
        for k in 0..6 {
            let (tip, end) = (4.0 * f64::from(k), 4.0 * f64::from(5 - k));
            s.run(&format!("LEADER 0,{tip} 40,{end} text=N{k}"));
            ids.push(s.last());
        }
        let reply = s.run("LEADER SPREAD DRAWING");
        assert!(reply.contains("overlapping=0"), "{reply}");
        assert!(reply.contains("crossing=0"), "{reply}");
        for (k, &id) in ids.iter().enumerate() {
            assert_eq!(s.leader(id).vertices[0], pt(0.0, 4.0 * k as f64), "the tip of N{k} stays");
        }
    }

    #[test]
    fn spread_uncrosses_two_leaders_whose_lines_cross_and_keeps_their_tips() {
        let mut s = Session::default();
        // Each leader's note is over the other's tip: their lines cross at (50, 50).
        s.run("LEADER 0,0 100,100 text=A");
        let a = s.last();
        s.run("LEADER 100,0 0,100 text=B");
        let b = s.last();
        let cross = |s: &Session| {
            let (p, q) = (s.leader(a).vertices.clone(), s.leader(b).vertices.clone());
            let side = |o: Point2, x: Point2, y: Point2| (x - o).cross(y - o);
            let (d1, d2) = (side(p[0], p[1], q[0]), side(p[0], p[1], q[1]));
            let (d3, d4) = (side(q[0], q[1], p[0]), side(q[0], q[1], p[1]));
            d1 * d2 < 0.0 && d3 * d4 < 0.0
        };
        assert!(cross(&s), "the premise: the lines cross");
        let reply = s.run("LEADER SPREAD DRAWING");
        assert!(reply.contains("crossing=0"), "{reply}");
        assert!(!cross(&s), "{reply}");
        assert_eq!(s.leader(a).vertices[0], pt(0.0, 0.0), "the tips stay");
        assert_eq!(s.leader(b).vertices[0], pt(100.0, 0.0));
    }

    #[test]
    fn spread_keeps_crowded_notes_apart_the_tips_still_and_again_moves_nothing() {
        let mut s = Session::default();
        // Five pits half a metre apart in a row: at 1:1000 a 2.5 mm note is 2.5 m high and its
        // words some metres long, so LEADER FOR's notes, all 10 mm up and right of their pits,
        // lie over one another.
        for k in 0..5 {
            point(
                &mut s,
                pt(f64::from(k) * 0.5, 0.0),
                "0",
                real("invert", 10.0 + f64::from(k)),
            );
        }
        s.run("LEADER FOR DRAWING template=\"IL {prop.invert:.2f}\"");
        let made = s.document.last_created_entities();
        assert_eq!(made.len(), 5);
        assert!(overlapping_notes(&s, &made) > 0, "the premise: crowded");
        let tips: Vec<Point2> = made.iter().map(|&id| s.leader(id).vertices[0]).collect();
        let steps = s.steps();
        let reply = s.run("LEADER SPREAD DRAWING");
        assert!(
            reply.contains("spread leaders=5") && reply.contains("overlapping=0"),
            "{reply}"
        );
        assert_eq!(s.steps(), steps + 1, "one step");
        assert_eq!(overlapping_notes(&s, &made), 0, "{reply}");
        for (&id, tip) in made.iter().zip(&tips) {
            assert_eq!(s.leader(id).vertices[0], *tip, "the tip of {id} stays");
            assert!(says(&s, id).starts_with("IL "), "the note still reads");
        }
        // Apart already: nothing moves, and no step is made.
        let again = s.run("LEADER SPREAD DRAWING");
        assert!(again.contains("moved=0"), "{again}");
        assert_eq!(s.steps(), steps + 1);
        s.run("UNDO");
        assert!(overlapping_notes(&s, &made) > 0, "undone, crowded again");
    }

    #[test]
    fn notes_clear_in_the_model_are_spread_for_the_turned_view_they_are_read_in() {
        // Five pits 4 m apart up a column, at 1:1000: their 2.5 m high notes clear each other
        // level in the model, but a plan view turned a quarter draws them level on its sheet,
        // running up the column, and there they lie over one another.
        let mut s = Session::default();
        for k in 0..5 {
            point(
                &mut s,
                pt(0.0, f64::from(k) * 4.0),
                "0",
                real("invert", 10.0 + f64::from(k)),
            );
        }
        s.run("LEADER FOR DRAWING template=\"IL {prop.invert:.2f}\"");
        let made = s.document.last_created_entities();
        let turned = 0.5 * std::f64::consts::PI;
        assert_eq!(overlapping_notes(&s, &made), 0, "the premise: clear level");
        assert!(
            overlapping_notes_read(&s, &made, turned) > 0,
            "the premise: crowded turned"
        );
        let reply = s.run("LEADER SPREAD DRAWING viewrotation=90");
        assert!(reply.contains(" overlapping=0"), "{reply}");
        assert_eq!(overlapping_notes_read(&s, &made, turned), 0, "{reply}");
    }

    #[test]
    fn viewrotation_is_the_rotation_a_sheets_plan_has_and_the_notes_are_spread_for_it() {
        // Five crowded pits, spread for a plan turned 30 degrees: as the sheet painter turns
        // the view by minus its rotation, the sheet's horizontal runs at +30 degrees in the
        // model, and spreading the notes measured so again finds nothing to move. Measured the
        // other way they are 60 degrees off and would meet.
        let mut s = Session::default();
        for k in 0..5 {
            point(
                &mut s,
                pt(f64::from(k) * 0.5, 0.0),
                "0",
                real("invert", 10.0 + f64::from(k)),
            );
        }
        s.run("LEADER FOR DRAWING template=\"IL {prop.invert:.2f}\"");
        let made = s.document.last_created_entities();
        let reply = s.run("LEADER SPREAD DRAWING viewrotation=30");
        assert!(reply.contains(" overlapping=0"), "{reply}");
        let again = spread_leaders(
            s.document.model(),
            made.clone(),
            s.document.annotation_scale(),
            &estimated_measure(),
            &leader_context(&s.document),
            DEFAULT_GAP_MM,
            30.0_f64.to_radians(),
        )
        .unwrap_or_else(|error| panic!("{}", error.describe()));
        assert_eq!(again.count.moved, 0, "{reply}");
        assert_eq!(again.count.overlapping, 0, "{reply}");
    }

    #[test]
    fn for_with_spread_makes_the_notes_apart_in_its_one_step() {
        let mut s = Session::default();
        for k in 0..5 {
            point(
                &mut s,
                pt(f64::from(k) * 0.5, 0.0),
                "0",
                real("invert", 10.0 + f64::from(k)),
            );
        }
        let steps = s.steps();
        let reply = s.run("LEADER FOR DRAWING template=\"IL {prop.invert:.2f}\" spread=on");
        assert!(reply.contains("created leaders=5"), "{reply}");
        // What spreading did is said, and here everything was cleared.
        assert!(reply.contains(" overlapping=0 onnotes=0"), "{reply}");
        assert!(!reply.contains(" moved=0 overlapping"), "{reply}");
        assert_eq!(s.steps(), steps + 1);
        let made = s.document.last_created_entities();
        assert_eq!(overlapping_notes(&s, &made), 0);
        assert!(
            s.refusal("LEADER FOR DRAWING text=A spread=lots")
                .contains("spread")
        );
    }

    #[test]
    fn notes_spreading_cannot_clear_are_named_by_id_and_every_other_is_clear() {
        // 200 notes on one point: the search has 176 places around a tip (16 directions at 11
        // distances), and two notes in one place meet, so at least 24 are left where they meet
        // another, and the reply names them for a person or an agent to move.
        let mut s = Session::default();
        for k in 0..200 {
            point(&mut s, pt(0.0, 0.0), "0", real("invert", f64::from(k)));
        }
        let reply = s.run("LEADER FOR DRAWING template=\"IL {prop.invert:.2f}\" spread=on");
        let made = s.document.last_created_entities();
        assert_eq!(made.len(), 200, "{reply}");
        let overlapping = reply
            .split(" overlapping=")
            .nth(1)
            .map(leading_number)
            .unwrap_or_else(|| panic!("{reply}"));
        let still: Vec<EntityId> = reply
            .split(" still=")
            .nth(1)
            .map(|rest| {
                rest.split_whitespace()
                    .next()
                    .unwrap_or_default()
                    .split(',')
                    .map(leading_number)
                    .collect()
            })
            .unwrap_or_default();
        assert!(overlapping >= 24, "{reply}");
        // Two notes in one place lie on each other: at least as many lie on a note.
        let on_notes = reply
            .split(" onnotes=")
            .nth(1)
            .map(leading_number)
            .unwrap_or_else(|| panic!("{reply}"));
        assert!((24..=overlapping).contains(&on_notes), "{reply}");
        assert_eq!(still.len() as u64, overlapping, "{reply}");
        assert!(still.iter().all(|id| made.contains(id)), "{reply}");
        let cleared: Vec<EntityId> = made
            .iter()
            .copied()
            .filter(|id| !still.contains(id))
            .collect();
        assert_eq!(overlapping_notes(&s, &cleared), 0);
        assert!(overlapping_notes(&s, &made) > 0);

        // LEADER SPREAD names its own in the same way: as many ids as it counts.
        let again = s.run("LEADER SPREAD DRAWING");
        let counted = again
            .split(" overlapping=")
            .nth(1)
            .map(leading_number)
            .unwrap_or_else(|| panic!("{again}"));
        let named = again.split(" still=").nth(1).map_or(0, |rest| {
            rest.split_whitespace()
                .next()
                .unwrap_or_default()
                .split(',')
                .count()
        });
        assert!(counted > 0, "{again}");
        assert_eq!(named as u64, counted, "{again}");
    }

    // The note of `LEADER 0,0 10,0 text=NOTE` at the default 1:1000, worked out by hand from
    // leader_draw's rules: 2.5 mm text is 2.5 m; the landing runs 2.5 m right from (10, 0) to
    // (12.5, 0) and the note starts half a height (1.25 m) beyond it, at (13.75, 0), set
    // middle-left; "NOTE" is 4 x 0.6 x 2.5 = 6 m wide. So its box is x 13.75 to 19.75, y -1.25 to
    // 1.25. The first place clear of what lies on it is the ring's second, the note's own
    // direction turned 22.5 degrees at its own 10 m: the vertex at (10 cos 22.5, 10 sin 22.5) =
    // (9.2388, 3.8268), whose note's box runs from y 2.577 up - 2.19 grown by the millimetre's
    // gap, clear of anything below y 1.74 grown.
    fn turned_once(pivot: Point2) -> Point2 {
        let angle = 22.5_f64.to_radians();
        Point2::new(pivot.x + 10.0 * angle.cos(), pivot.y + 10.0 * angle.sin())
    }

    fn near(a: Point2, b: Point2) -> bool {
        (a.x - b.x).abs() < 1e-9 && (a.y - b.y).abs() < 1e-9
    }

    #[test]
    fn a_note_on_a_text_or_a_label_is_moved_off_it_like_a_note_on_a_note() {
        let mut s = Session::default();
        s.run("LABELSTYLE DEFAULTS");
        // A text 1 m high at (15, -0.5), bottom-left: "WORDS" is 5 x 0.6 x 1 = 3 m long, so its
        // box is x 15 to 18, y -0.5 to 0.5 - inside the note's (x 13.75 to 19.75, y +-1.25).
        s.run("TEXT 15,-0.5 1 \"WORDS\"");
        let text = Box2::new(pt(15.0, -0.5), pt(18.0, 0.5));
        let on_text = made(&mut s, "LEADER 0,0 10,0 text=NOTE");
        // A label pinned (at=) middle-centre at (16.75, 99), 2.5 m high: "LOT" is 4.5 m long,
        // so its box is about x 14.5 to 19, y 97.75 to 100.25 - on the note of the leader 100 m
        // up (y 98.75 to 101.25). Pinned at y 100 its laid-out box rose past the turned note's
        // grown edge (y 101.58), a third of a metre above the estimate; a metre lower leaves the
        // placement nowhere near that edge. Its point is 29 m below, out of every note's way.
        let lot = point(&mut s, pt(16.75, 70.0), "0", PropertyMap::new());
        s.run(&format!("SELECT {lot}"));
        s.run("PROP SET point P1");
        s.run(&format!("LABEL {lot} style=\"Point Number\""));
        let label = s.last();
        s.run(&format!("LABEL SET {label} at=16.75,99 text=LOT"));
        let words = Box2::new(pt(14.5, 97.75), pt(19.0, 100.25));
        let on_label = made(&mut s, "LEADER 0,100 10,100 text=NOTE");
        assert!(boxes_overlap(&note_box(&s, on_text, 0.0), &text), "the premise");
        assert!(boxes_overlap(&note_box(&s, on_label, 0.0), &words), "the premise");

        let reply = s.run(&format!("LEADER SPREAD {on_text} {on_label}"));
        // Both moved, and nothing is left on words or across lines.
        assert!(
            reply.contains("spread leaders=2 moved=2 overlapping=0 onnotes=0 online=0 gap=1"),
            "{reply}"
        );
        assert!(!boxes_overlap(&note_box(&s, on_text, 0.0), &text));
        assert!(!boxes_overlap(&note_box(&s, on_label, 0.0), &words));
        assert!(near(hang(&s, on_text), turned_once(pt(0.0, 0.0))), "{reply}");
        assert!(near(hang(&s, on_label), turned_once(pt(0.0, 100.0))), "{reply}");
    }

    #[test]
    fn a_note_across_a_line_is_moved_off_it_where_there_is_room() {
        let mut s = Session::default();
        // A line up through the note's box (x 13.75 to 19.75, y +-1.25) at x 16, from y -3 to
        // 1.5: below the note's place turned 22.5 degrees, whose box starts at y 2.577.
        s.run("LINE 16,-3 16,1.5");
        let id = made(&mut s, "LEADER 0,0 10,0 text=NOTE");
        assert!(
            segment_meets_box(pt(16.0, -3.0), pt(16.0, 1.5), &note_box(&s, id, 0.0)),
            "the premise"
        );
        let steps = s.steps();
        let reply = s.run(&format!("LEADER SPREAD {id}"));
        assert!(
            reply.contains("moved=1 overlapping=0 onnotes=0 online=0"),
            "{reply}"
        );
        assert_eq!(s.steps(), steps + 1);
        assert!(near(hang(&s, id), turned_once(pt(0.0, 0.0))), "{reply}");
        assert!(!segment_meets_box(
            pt(16.0, -3.0),
            pt(16.0, 1.5),
            &note_box(&s, id, 0.0)
        ));
    }

    #[test]
    fn a_note_with_linework_everywhere_stays_put_and_is_counted_online_not_overlapping() {
        let mut s = Session::default();
        // Level lines 2 m apart from y -130 to 130, x -140 to 140: every place the search tries
        // (out to 12 times the note's 10 m, 120 m, plus the note's 8.75 m of landing and words)
        // lies on them, and a 2.5 m high level note always has one through it.
        for k in -65..=65 {
            let y = 2 * k;
            s.run(&format!("LINE -140,{y} 140,{y}"));
        }
        let id = made(&mut s, "LEADER 0,0 10,0 text=NOTE");
        assert!(
            segment_meets_box(pt(-140.0, 0.0), pt(140.0, 0.0), &note_box(&s, id, 0.0)),
            "the premise"
        );
        let steps = s.steps();
        let reply = s.run(&format!("LEADER SPREAD {id}"));
        // Clear of words and leader lines where it is, it has nowhere clear of the lines either:
        // it stays exactly where it was, no step is made, and it is counted apart from overlapping.
        assert!(
            reply.contains("spread leaders=1 moved=0 overlapping=0 onnotes=0 online=1 gap=1"),
            "{reply}"
        );
        assert!(!reply.contains("still="), "{reply}");
        assert_eq!(s.steps(), steps, "nothing moved, no step");
        assert_eq!(hang(&s, id), pt(10.0, 0.0));

        // LEADER FOR says the same of the leader it makes: a point at the first leader's tip gets
        // a note 10 mm (10 m) out at 45 degrees, at (7.07, 7.07), its box x 10.82 to 15.32 and y
        // 5.82 to 8.32 - across the lines at y 6 and 8, and clear of the first leader's note
        // (below y 1.25) and line (along y 0).
        let pit = point(&mut s, pt(0.0, 0.0), "0", PropertyMap::new());
        let made_reply = s.run(&format!("LEADER FOR {pit} text=PIT spread=on"));
        assert!(
            made_reply.contains(" moved=0 overlapping=0 onnotes=0 online=1"),
            "{made_reply}"
        );
    }

    #[test]
    fn notes_among_words_and_lines_spread_the_same_way_every_time() {
        let mut s = Session::default();
        for k in 0..5 {
            point(
                &mut s,
                pt(f64::from(k) * 0.5, 0.0),
                "0",
                real("invert", 10.0 + f64::from(k)),
            );
        }
        // Crowded notes 10 mm up and right of their pits, with a text and two lines among them
        // (which LEADER FOR skips: they have no invert to say).
        s.run("TEXT 9,6 1 \"KERB\"");
        s.run("LINE -20,12 40,12");
        s.run("LINE 14,-20 14,30");
        s.run("LEADER FOR DRAWING template=\"IL {prop.invert:.2f}\"");
        let made = s.document.last_created_entities();
        assert_eq!(made.len(), 5);
        let hangs = |s: &Session| -> Vec<Point2> { made.iter().map(|&id| hang(s, id)).collect() };
        let first = s.run("LEADER SPREAD DRAWING");
        assert!(!first.contains(" moved=0 "), "the premise: some move: {first}");
        let spread = hangs(&s);
        s.run("UNDO");
        let second = s.run("LEADER SPREAD DRAWING");
        assert_eq!(second, first);
        assert_eq!(hangs(&s), spread);
        // And the edit worked out again from the same drawing is the same edit.
        let again = |s: &Session| {
            spread_leaders(
                s.document.model(),
                made.clone(),
                s.document.annotation_scale(),
                &estimated_measure(),
                &leader_context(&s.document),
                DEFAULT_GAP_MM,
                0.0,
            )
            .unwrap_or_else(|error| panic!("{}", error.describe()))
        };
        s.run("UNDO");
        let (one, two) = (again(&s), again(&s));
        assert_eq!(one.count, two.count);
        assert_eq!(one.still, two.still);
    }

    #[test]
    fn balloon_for_numbers_the_balloons_of_a_scope_and_renumber_takes_one_too() {
        let Levels { mut s, q3, .. } = Levels::new();
        let made_reply = s.run("BALLOON FOR LAYERS plan");
        assert!(made_reply.contains("created balloons=2"), "{made_reply}");
        let balloons = s.document.last_created_entities();
        assert_eq!(balloons.len(), 2);
        // On from the highest there is (none): 1 and 2.
        assert_eq!(s.leader(balloons[0]).text, "1");
        assert_eq!(s.leader(balloons[1]).text, "2");

        // A third on another layer, numbered 3; renumber only the layer plan's.
        s.run("LAYER SET other");
        let third = made(&mut s, &format!("BALLOON FOR {q3}"));
        assert_eq!(s.leader(third).text, "3");
        s.run("LAYER SET 0");
        let steps = s.steps();
        // The scope is the leaders' own layer: they were made on layer 0, so
        // LAYERS plan takes none and nothing is renumbered.
        let none = s.run("BALLOON RENUMBER LAYERS plan start=10");
        assert_eq!(
            none,
            "scope=layers layers=plan sublayers=yes matched=0\nballoons=0 renumbered=0"
        );
        assert_eq!(s.steps(), steps);
        // By id: the two on layer 0 become 10 and 11, the one on other keeps 3.
        let two = s.run("BALLOON RENUMBER DRAWING WHERE LAYER=0 start=10");
        assert_eq!(
            two,
            "scope=drawing where=\"LAYER=0\" matched=2\nballoons=2 renumbered=2"
        );
        assert_eq!(s.leader(balloons[0]).text, "10");
        assert_eq!(s.leader(balloons[1]).text, "11");
        assert_eq!(s.leader(third).text, "3");
        // With no scope: every numbered balloon, in the order made, from 1.
        let every = s.run("BALLOON RENUMBER");
        // 10 -> 1 and 11 -> 2 change; the third already says 3.
        assert_eq!(every, "balloons=3 renumbered=2");
        assert_eq!(s.leader(balloons[0]).text, "1");
        assert_eq!(s.leader(third).text, "3");
    }

    // ---- the names a note reads follow a rename (L3) -----------------------------------------------

    #[test]
    fn renaming_a_surface_rewrites_the_notes_that_read_it_in_the_same_undo_step() {
        let Ground { mut s, pit } = Ground::new();
        let above = made(
            &mut s,
            &format!("LEADER #{pit} 40,50 preset=surface surface=ground"),
        );
        // A name in another case is the same surface (the store finds it so).
        let level = made(
            &mut s,
            &(format!("LEADER #{pit} 41,51 ") + "template=\"{surface.GROUND:.2f} / {{x}}\""),
        );
        assert_eq!(says(&s, above), "+4.000");
        assert_eq!(says(&s, level), "21.00 / {x}");
        let steps = s.steps();

        let reply = s.run("SURFACE RENAME ground eg");
        assert!(
            reply.contains("renamed surface=ground name=eg corridors=0 roadobjects=0 leaders=2"),
            "{reply}"
        );
        assert_eq!(s.leader(above).text, "{dsurface.eg:+.3f}");
        assert_eq!(
            s.leader(level).text,
            "{surface.eg:.2f} / {{x}}",
            "the steps, the literal text and the doubled braces are kept"
        );
        assert_eq!(
            says(&s, above),
            "+4.000",
            "the note reads the renamed surface"
        );
        assert_eq!(says(&s, level), "21.00 / {x}");
        assert_eq!(
            s.steps(),
            steps + 1,
            "the surface and its readers, one step"
        );

        s.run("UNDO");
        assert_eq!(s.leader(above).text, "{dsurface.ground:+.3f}");
        assert!(s.document.surfaces().find("ground").is_some());
        assert_eq!(says(&s, above), "+4.000");
    }

    #[test]
    fn a_name_a_note_cannot_write_leaves_the_readers_and_says_so_in_a_warning() {
        let Ground { mut s, pit } = Ground::new();
        let above = made(
            &mut s,
            &format!("LEADER #{pit} 40,50 preset=surface surface=ground"),
        );
        // ':' starts a step in a field, so "a:b" cannot be a surface a note names.
        let reply = s.run("SURFACE RENAME ground a:b");
        assert!(reply.contains("leaders=0"), "{reply}");
        assert!(
            reply.contains("warning leaders=1 still read surface ground"),
            "{reply}"
        );
        assert_eq!(
            s.leader(above).text,
            "{dsurface.ground:+.3f}",
            "left, not half-rewritten"
        );
        assert!(
            s.document.surfaces().find("a:b").is_some(),
            "the rename itself was done"
        );
    }

    #[test]
    fn a_leader_on_a_locked_layer_is_left_reading_the_old_name_and_the_rename_still_runs() {
        let Ground { mut s, pit } = Ground::new();
        s.run("LAYER SET notes");
        let locked = made(
            &mut s,
            &format!("LEADER #{pit} 40,50 preset=surface surface=ground"),
        );
        s.run("LAYER SET 0");
        let free = made(
            &mut s,
            &format!("LEADER #{pit} 41,51 preset=surface surface=ground"),
        );
        s.run("LAYER LOCK notes");
        let reply = s.run("SURFACE RENAME ground eg");
        assert!(reply.contains("leaders=1"), "{reply}");
        assert!(
            reply.contains("warning leaders=1 still read surface ground"),
            "{reply}"
        );
        assert_eq!(s.leader(locked).text, "{dsurface.ground:+.3f}");
        assert_eq!(s.leader(free).text, "{dsurface.eg:+.3f}");
    }

    #[test]
    fn an_alignments_name_is_exact_and_counted_when_it_is_deleted() {
        let mut s = Session::default();
        s.run("ALIGN NEW MC01 0,0 100,0");
        let pit = point(&mut s, pt(30.0, 5.0), "0", PropertyMap::new());
        s.run(&format!(
            "LEADER #{pit} 40,10 preset=station alignment=MC01"
        ));
        s.run(&(format!("LEADER #{pit} 41,11 ") + "template=\"{offset.MC01:+.3f}\""));
        // A note that names neither is not counted.
        s.run(&(format!("LEADER #{pit} 42,12 ") + "template=\"{id}\""));
        assert_eq!(
            leaders_reading(s.document.model(), ReadKind::Alignment, "MC01"),
            2
        );
        assert_eq!(
            leaders_reading(s.document.model(), ReadKind::Alignment, "mc01"),
            0,
            "an alignment is found exactly"
        );
        assert_eq!(
            leaders_reading(s.document.model(), ReadKind::Surface, "MC01"),
            0
        );

        let reply = s.run("ALIGN DELETE MC01");
        assert!(reply.contains("alignment MC01 deleted"), "{reply}");
        assert!(
            reply.contains("warning leaders=2 read alignment MC01 and will read nothing now"),
            "{reply}"
        );
        // None read it any more: no warning for an alignment nobody reads.
        s.run("ALIGN NEW MC02 0,0 100,0");
        assert!(!s.run("ALIGN DELETE MC02").contains("warning"));
    }

    #[test]
    fn rename_leader_reads_follows_an_alignment_by_the_function_the_rename_will_use() {
        let mut s = Session::default();
        s.run("ALIGN NEW MC01 0,0 100,0");
        let pit = point(&mut s, pt(30.0, 5.0), "0", PropertyMap::new());
        let station = made(
            &mut s,
            &format!("LEADER #{pit} 40,10 preset=station alignment=MC01"),
        );
        assert_eq!(
            s.leader(station).text,
            "CH {station.MC01:ch}\nOS {offset.MC01:+.3f}"
        );
        let renamed =
            rename_leader_reads(s.document.model(), ReadKind::Alignment, "MC01", "Main Rd");
        assert_eq!(renamed.followed, 1);
        assert_eq!(renamed.unfollowed, 0);
        let Some(command) = renamed.command else {
            panic!("no command follows MC01");
        };
        assert!(s.document.execute(command).is_ok());
        // Both fields, with a blank in the name as a note writes one; the line
        // break and the steps are kept.
        assert_eq!(
            s.leader(station).text,
            "CH {station.Main Rd:ch}\nOS {offset.Main Rd:+.3f}"
        );
        // A rename to its own spelling changes nothing and makes no command.
        assert!(
            rename_leader_reads(
                s.document.model(),
                ReadKind::Alignment,
                "Main Rd",
                "Main Rd"
            )
            .command
            .is_none()
        );
        // Nothing reads it, so nothing is made.
        assert!(
            rename_leader_reads(s.document.model(), ReadKind::Alignment, "none", "x")
                .command
                .is_none()
        );
    }

    #[test]
    fn template_fields_are_renamed_and_everything_else_of_the_template_is_kept() {
        let rename = |name: &str| -> Option<String> {
            if name == "dsurface.Ground" {
                return Some(String::from("dsurface.eg"));
            }
            None
        };
        // The braces doubled to be literal, the line break, the other fields
        // and the steps stay as they were.
        assert_eq!(
            rename_template_fields(
                "{{x}} {dsurface.Ground:+.3f}\nCUT {cut.ground:.3f} {{",
                &rename
            ),
            "{{x}} {dsurface.eg:+.3f}\nCUT {cut.ground:.3f} {{"
        );
        // A field with no step.
        assert_eq!(
            rename_template_fields("{dsurface.Ground}", &rename),
            "{dsurface.eg}"
        );
        // Braces that do not balance name nothing: the template comes back as
        // it was.
        assert_eq!(
            rename_template_fields("{dsurface.Ground", &rename),
            "{dsurface.Ground"
        );
        assert_eq!(
            rename_template_fields("dsurface.Ground}", &rename),
            "dsurface.Ground}"
        );
        assert_eq!(rename_template_fields("", &rename), "");
    }

    // ---- the JSON's guard against a byte that is not UTF-8 (L4) -----------------------------------
    //
    // AByteThatIsNotUtf8InAnyNameIsWrittenAsTheReplacementCharacterNotThrown
    // is not twinned: see the file's comment.

    #[test]
    fn a_leaders_report_round_trips_through_the_documents_json_and_an_empty_one_is_an_empty_list() {
        let Pits { s, p1, .. } = Pits::new();
        let json = leaders_json(&s.document, &[], None);
        assert!(
            json.contains("\"template\": \"IL {prop.invert:.2f}\""),
            "{json}"
        );
        assert!(!json.contains("\"scope\""));
        // `only` empty is every leader, as it always was; an explicit empty
        // list in the report is none.
        assert!(leaders_json(&s.document, &[], None).contains("\"id\": "));
        let nothing: &[EntityId] = &[];
        let none = leaders_report(&s.document, Some(nothing), None);
        assert!(none.leaders.is_empty());
        assert_eq!(leaders_report(&s.document, None, None).leaders.len(), 5);
        let on_p1 = leaders_report(&s.document, None, Some(p1));
        assert_eq!(on_p1.leaders.len(), 3, "a1, a3 and a4 are on p1");
    }

    // ---- the words the Leaders manager hands to the verbs ----------------------------------------------

    #[test]
    fn an_anchor_word_reads_back_as_the_same_place_the_dialog_showed() {
        let mut s = Session::default();
        let pit = point(&mut s, pt(0.0, 0.0), "0", PropertyMap::new());
        let line = made(&mut s, "LINE 0,0 40,0");
        let circle = made(&mut s, "CIRCLE 100,0 5");
        let open = made(&mut s, "PLINE 0,50 10,50 10,60 20,60");
        let lot = made(&mut s, "PLINE 0,100 10,100 10,110 0,110 C");
        let leader = made(&mut s, "LEADER 0,0 5,5 text=A");
        // Every kind of place the dialog or a tool can name, on an entity that
        // has it: the verb must read the word back as exactly this reference,
        // the fraction included.
        let places = [
            anchor(pit, AnchorPoint::Position, 0, 0.0),
            anchor(line, AnchorPoint::Start, 0, 0.0),
            anchor(line, AnchorPoint::End, 0, 0.0),
            anchor(line, AnchorPoint::Mid, 0, 0.0),
            anchor(line, AnchorPoint::Along, 0, 0.123456),
            anchor(circle, AnchorPoint::Centre, 0, 0.0),
            anchor(circle, AnchorPoint::Along, 0, 0.5),
            anchor(open, AnchorPoint::Vertex, 2, 0.0),
            anchor(open, AnchorPoint::SegmentMid, 1, 0.0),
            anchor(open, AnchorPoint::Along, 1, 0.25),
            anchor(lot, AnchorPoint::Inside, 0, 0.0),
        ];
        for place in places {
            let word = anchor_word(&place);
            s.run(&format!("LEADER SET {leader} tip={word}"));
            assert_eq!(s.leader(leader).tip_ref, place, "{word}");
        }
        assert_eq!(
            anchor_word(&anchor(12, AnchorPoint::Along, 3, 0.25)),
            "#12.along3:0.25"
        );
        assert_eq!(
            anchor_word(&anchor(12, AnchorPoint::Vertex, 4, 0.0)),
            "#12.v4"
        );
    }
}
