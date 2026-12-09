// (Rust only) A set of several series - utilities plans and drainage plans,
// each with its overview first - on the command line (docs/plotting.md,
// "Series and their overviews"; sheet_verbs.rs, generators.rs, key_plan.rs):
// GENERATE along lays north-up tiles along an alignment, every GENERATE kind
// puts its sheets in a series= and has their plans hide hidden=, SHEET SET
// series= moves a sheet between series, GENERATE overview puts a series'
// notes and key plan before its first sheet, and a key plan of a series
// outlines only its sheets, "Sheet N", at a round scale a person reads.
//
// The expectations are worked by hand in the comments, from the A3 tiling
// area of the built-in frame: 24..409 x 36..286 mm, 385 x 250 mm, so a tile
// at 1 : 500 is 192.5 x 125 m of ground (docs/plotting.md, "Layout").

use katana_entity::CustomisationSheetNote;
use katana_cad::plot::round_scale_at_least;
use katana_cad::plotting::key_plan::{
    fit_key_plan, key_plan_outlines_in, model_placer, outline_caption, place_plan_on_sheet,
};
use katana_cad::plotting::sheet_json::{sheet_set_from_json, sheet_set_to_json};
use katana_cad::plotting::{Sheet, SheetSet, Viewport, ViewportKind, WorldMarkKind};
use katana_core::ErrorCode;
use katana_geometry::alignment::solve_alignment;
use katana_geometry::{Box2, Point2};

use crate::{Session, contains, must, near};

// A straight road from (0, 0) to (600, 450): 750 m long, running along
// (0.8, 0.6), so chainage s is the point (0.8 s, 0.6 s).
fn diagonal_road() -> Session {
    let mut s = Session::default();
    s.ok("ALIGN NEW ROAD 0,0 600,450");
    s
}

#[track_caller]
fn plan(sheet: &Sheet) -> &Viewport {
    match sheet
        .viewports
        .iter()
        .find(|viewport| viewport.kind == ViewportKind::Plan)
    {
        Some(viewport) => viewport,
        None => panic!("sheet {} has no plan", sheet.id),
    }
}

#[track_caller]
fn key_plan(sheet: &Sheet) -> &Viewport {
    match sheet
        .viewports
        .iter()
        .find(|viewport| viewport.kind == ViewportKind::KeyPlan)
    {
        Some(viewport) => viewport,
        None => panic!("sheet {} has no key plan", sheet.id),
    }
}

fn note(name: &str, title: &str, text: &str, emphasis: &str) -> CustomisationSheetNote {
    CustomisationSheetNote {
        name: String::from(name),
        title: String::from(title),
        text: String::from(text),
        emphasis: String::from(emphasis),
    }
}

// Three of the overview's notes, invented words, offered as a customisation
// offers them: the classification on grey, a warning in bold, a legend box
// framed in magenta. The fourth is not one an overview takes unasked.
fn offer_notes(s: &mut Session) {
    s.document.set_sheet_notes(vec![
        note(
            "sui-classification",
            "NOTES ON THE CLASSIFICATION",
            "Quality levels describe how the information was gathered.\nLevel B is detected \
             electronically.",
            "shaded",
        ),
        note(
            "plan-warnings",
            "",
            "NOT ALL CONNECTIONS HAVE BEEN LOCATED.",
            "bold",
        ),
        note(
            "extent-investigation",
            "",
            "INDICATES EXTENT OF INVESTIGATION",
            "boxed-magenta",
        ),
        note("site-access", "ACCESS", "Gate code from the office.", ""),
    ]);
}

// A plan viewport of `rect` (paper mm) at a fixed 1 : `scale` over `centre`.
fn fixed_plan(id: &str, rect: Box2, scale: f64, centre: Point2) -> Viewport {
    Viewport {
        id: String::from(id),
        kind: ViewportKind::Plan,
        rect,
        scale,
        centre,
        ..Viewport::default()
    }
}

// A rectangle on the paper, to a nanometre: the tiling area is the frame's
// drawing area less 1 mm, worked in doubles.
#[track_caller]
fn expect_rect(rect: &Box2, x0: f64, y0: f64, x1: f64, y1: f64) {
    near(rect.min.x, x0, 1e-9);
    near(rect.min.y, y0, 1e-9);
    near(rect.max.x, x1, 1e-9);
    near(rect.max.y, y1, 1e-9);
}

mod sheet_series {
    use super::*;

    #[test]
    fn an_overview_is_drawn_on_its_series_paper_and_frame_unless_the_line_names_its_own() {
        let mut s = diagonal_road();
        offer_notes(&mut s);
        s.ok("GENERATE along alignment=ROAD scale=500 series=utilities paper=A1 orientation=portrait");
        s.ok("GENERATE overview series=utilities notes=none");
        let set = s.set();
        assert_eq!(set.sheets[0].name, "UTILITIES OVERVIEW");
        assert_eq!(set.sheets[0].paper, set.sheets[1].paper);
        assert!(!set.sheets[0].landscape, "portrait, as its plans are");
        assert_eq!(set.sheets[0].frame, set.sheets[1].frame);
        // Named on the line, the line's.
        s.ok("GENERATE overview series=utilities notes=none paper=A3 orientation=landscape");
        let set = s.set();
        assert_ne!(set.sheets[0].paper, set.sheets[2].paper);
        assert!(set.sheets[0].landscape);
    }

    #[test]
    fn along_tiles_cover_a_straight_diagonal_road_north_up_each_overlapping_the_next_by_ten_metres()
    {
        // A tile holds the road with a twentieth of its sides to spare each
        // way (STRIP_FILL 0.9): 173.25 x 112.5 m. Along (0.8, 0.6) a stretch
        // of L metres spans 0.8 L across and 0.6 L up, so the up is the limit:
        // L = 112.5 / 0.6 = 187.5 m (across it would allow 216.5625). Each
        // tile then starts 10 m back: 0..187.5, 177.5..365, 355..542.5,
        // 532.5..720 and 710..750, five tiles, each centred on its stretch's
        // middle chainage 93.75, 271.25, 448.75, 626.25 and 730 - the points
        // (75, 56.25), (217, 162.75), (359, 269.25), (501, 375.75), (584, 438).
        let mut s = diagonal_road();
        let steps = s.steps();
        let reply = s.ok("GENERATE along alignment=ROAD scale=500");
        assert!(contains(&reply, "generated 5 sheets: 1 to 5"), "{reply}");
        assert_eq!(s.steps(), steps + 1);
        assert_eq!(s.document.history().undo_name(), "GENERATE_SHEETS");
        let set = s.set();
        assert_eq!(set.sheets.len(), 5);
        let stretches = [
            (0.0, 187.5),
            (177.5, 365.0),
            (355.0, 542.5),
            (532.5, 720.0),
            (710.0, 750.0),
        ];
        let centres = [
            (75.0, 56.25),
            (217.0, 162.75),
            (359.0, 269.25),
            (501.0, 375.75),
            (584.0, 438.0),
        ];
        for (i, sheet) in set.sheets.iter().enumerate() {
            let view = plan(sheet);
            // North up, always: never turned to the road's bearing.
            assert_eq!(view.rotation, 0.0, "sheet {}", i + 1);
            assert_eq!(view.scale, 500.0);
            assert!(!view.auto_scale && !view.auto_centre);
            assert!(view.north_arrow && view.scale_bar);
            near(view.source.chainage_from, stretches[i].0, 1e-5);
            near(view.source.chainage_to, stretches[i].1, 1e-5);
            near(view.centre.x, centres[i].0, 1e-5);
            near(view.centre.y, centres[i].1, 1e-5);
            assert_eq!(view.source.alignment, "ROAD");
        }
        assert_eq!(set.sheets[0].name, "ROAD CH 0.000 TO 187.500");
        // Neighbours share 10 m of the road; the match line is in its middle,
        // at CH 182.5 between the first two, leading each to the other.
        let first = plan(&set.sheets[0]);
        assert_eq!(first.marks.len(), 1);
        assert_eq!(first.marks[0].kind, WorldMarkKind::MatchLine);
        assert_eq!(first.marks[0].label, "MATCH LINE CH 182.500");
        assert_eq!(first.marks[0].sheet, set.sheets[1].id);
        let second = plan(&set.sheets[1]);
        assert_eq!(second.marks.len(), 2);
        assert_eq!(second.marks[0].label, "MATCH LINE CH 182.500");
        assert_eq!(second.marks[1].label, "MATCH LINE CH 360.000");

        // The same line on the same drawing gives the same sheets.
        let mut again = diagonal_road();
        again.ok("GENERATE along alignment=ROAD scale=500");
        assert_eq!(again.set().sheets, set.sheets);
    }

    #[test]
    fn along_tiles_round_a_corner_hold_every_metre_of_their_stretch_and_share_the_overlap() {
        // East 400 m and then north 300 m: no tile can be centred on the
        // corner's stretch and hold it, so there the tile takes the middle of
        // the stretch's extent. Whatever the bend, each tile's ground holds
        // every metre of its stretch, the first starts at the start and the
        // last ends at the end, and neighbours share at least the overlap.
        let mut s = Session::default();
        s.ok("ALIGN NEW ROAD 0,0 400,0 400,300");
        s.ok("GENERATE along scale=500 overlap=15");
        let set = s.set();
        let road = must(solve_alignment(
            &s.document
                .model()
                .alignments
                .find("ROAD")
                .expect("ROAD")
                .horizontal,
        ));
        assert!(set.sheets.len() >= 4, "{} tiles", set.sheets.len());
        near(
            plan(&set.sheets[0]).source.chainage_from,
            road.start_station(),
            1e-9,
        );
        near(
            plan(set.sheets.last().expect("a tile")).source.chainage_to,
            road.end_station(),
            1e-9,
        );
        for (i, sheet) in set.sheets.iter().enumerate() {
            let view = plan(sheet);
            assert_eq!(view.rotation, 0.0);
            let (a, b) = (view.source.chainage_from, view.source.chainage_to);
            let mut station = a;
            while station <= b {
                let p = road.point_at_station(station).expect("on the road");
                assert!(
                    (p.x - view.centre.x).abs() <= 96.25 + 1e-6
                        && (p.y - view.centre.y).abs() <= 62.5 + 1e-6,
                    "CH {station} is off tile {}",
                    i + 1
                );
                station += 1.0;
            }
            if let Some(next) = set.sheets.get(i + 1) {
                assert!(plan(next).source.chainage_from <= b - 15.0 + 1e-6);
            }
        }
    }

    #[test]
    fn along_is_refused_without_an_alignment_at_an_automatic_scale_or_with_an_overlap_past_a_tile()
    {
        let mut empty = Session::default();
        assert_eq!(
            empty.refused("GENERATE along scale=500").message,
            "the drawing has no alignment: define one with ALIGN NEW"
        );
        let mut s = diagonal_road();
        let steps = s.steps();
        assert!(contains(
            &s.refused("GENERATE along scale=auto").message,
            "GENERATE ALONG needs a scale"
        ));
        // A tile holds 173.25 x 112.5 m of road; 120 m of overlap is more
        // than any stretch the tile is sure to hold.
        assert_eq!(
            s.refused("GENERATE along overlap=120").message,
            "the overlap must be at least zero and less than a tile holds"
        );
        assert_eq!(
            s.refused("GENERATE along keyplan=on").message,
            "GENERATE ALONG takes no option keyplan=; it takes paper orientation frame alignment \
             scale overlap from to series hidden alignments pointmarks replace"
        );
        assert_eq!(
            s.refused("GENERATE along from=400 to=300").message,
            "the chainage range is empty"
        );
        assert!(s.set().sheets.is_empty());
        assert_eq!(s.steps(), steps);
    }

    #[test]
    fn every_generated_sheet_takes_the_series_and_its_plans_hide_the_layers_and_their_sublayers() {
        let mut s = diagonal_road();
        let reply = s.ok(
            "GENERATE along alignment=ROAD scale=500 series=utilities hidden=drainage,services/storm",
        );
        assert!(contains(
            &reply,
            "legendblock=on views=1 series=\"utilities\""
        ));
        let set = s.set();
        assert_eq!(set.sheets.len(), 5);
        for sheet in &set.sheets {
            assert_eq!(sheet.series, "utilities");
            let hidden = &plan(sheet).hidden_layers;
            assert!(hidden.hides("drainage"));
            assert!(hidden.hides("drainage/pits"), "a sublayer is hidden with its layer");
            assert!(hidden.hides("services/storm"));
            assert!(!hidden.hides("services/water"));
        }
        // A grid's key plan sheet joins the series, and its key plan outlines
        // that series alone.
        s.ok("GENERATE grid area=0,0,100,100 scale=500 empty=on series=drainage");
        let set = s.set();
        assert_eq!(set.sheets.len(), 7);
        assert_eq!(set.sheets[5].series, "drainage");
        assert_eq!(key_plan(&set.sheets[5]).series, "drainage");
        assert_eq!(set.sheets[6].series, "drainage");
        // The numbering stays the whole set's: the grid's tile is sheet 7.
        assert!(contains(&s.ok("SHEETS LIST"), "sheet 7 id="));
    }

    #[test]
    fn sheet_set_puts_a_sheet_in_a_series_and_an_empty_series_takes_it_out_in_one_step_each() {
        let mut s = Session::default();
        s.ok("SHEET NEW PLAN");
        let steps = s.steps();
        assert_eq!(
            s.ok("SHEET SET 1 series=drainage"),
            "set sheet 1 id=s1 name=\"PLAN\" paper=A3 orientation=landscape frame=a3_landscape \
             legendblock=on views=0 series=\"drainage\""
        );
        assert_eq!(s.set().sheets[0].series, "drainage");
        assert_eq!(s.steps(), steps + 1);
        assert_eq!(s.document.history().undo_name(), "EDIT_SHEET");
        assert_eq!(
            s.ok("SHEET SET 1 series=\"\""),
            "set sheet 1 id=s1 name=\"PLAN\" paper=A3 orientation=landscape frame=a3_landscape \
             legendblock=on views=0"
        );
        assert!(s.set().sheets[0].series.is_empty());
        assert!(s.document.undo().is_ok());
        assert_eq!(s.set().sheets[0].series, "drainage");
    }

    #[test]
    fn view_set_takes_a_key_plans_series_and_a_notes_emphasis_and_refuses_them_on_other_views() {
        let mut s = Session::default();
        s.ok("SHEET NEW OVERVIEW");
        s.ok("VIEW ADD 1 key_plan");
        s.ok("VIEW ADD 1 notes");
        assert!(contains(
            &s.ok("VIEW SET vp1 series=utilities"),
            "series=\"utilities\""
        ));
        assert_eq!(s.set().sheets[0].viewports[0].series, "utilities");
        // A person's word for an emphasis is stored by its name.
        assert!(contains(
            &s.ok("VIEW SET vp2 emphasis=Red"),
            "emphasis=\"warning\""
        ));
        s.ok("VIEW SET vp2 emphasis=boxed-magenta");
        assert_eq!(s.set().sheets[0].viewports[1].emphasis, "boxed-magenta");
        s.ok("VIEW SET vp2 emphasis=plain");
        assert_eq!(s.set().sheets[0].viewports[1].emphasis, "");
        assert!(contains(
            &s.refused("VIEW SET vp2 emphasis=sparkly").message,
            "emphasis= is plain, bold, warning, shaded"
        ));
        assert_eq!(
            s.refused("VIEW SET vp1 emphasis=bold").message,
            "emphasis= is for notes views, not key_plan"
        );
        assert_eq!(
            s.refused("VIEW SET vp2 series=drainage").message,
            "series= is for key_plan views, not notes"
        );
    }

    #[test]
    fn view_set_pointmarks_hides_a_plans_survey_shot_crosses_and_says_so_until_turned_back_on() {
        let mut s = Session::default();
        s.ok("SHEET NEW PLAN");
        s.ok("VIEW ADD 1 plan");
        s.ok("VIEW ADD 1 notes");
        assert!(s.set().sheets[0].viewports[0].point_marks, "a plan draws them by default");
        let steps = s.steps();
        assert!(contains(&s.ok("VIEW SET vp1 pointmarks=off"), "pointmarks=off"));
        assert_eq!(s.steps(), steps + 1);
        assert!(!s.set().sheets[0].viewports[0].point_marks);
        assert!(contains(&s.ok("VIEW LIST"), "pointmarks=off"));
        // On again, the reply says nothing of them: on is the default.
        assert!(!contains(&s.ok("VIEW SET vp1 pointmarks=on"), "pointmarks"));
        assert!(s.set().sheets[0].viewports[0].point_marks);
        assert_eq!(
            s.refused("VIEW SET vp2 pointmarks=off").message,
            "pointmarks= is for plan and key_plan views, not notes"
        );
    }

    #[test]
    fn a_series_and_an_emphasis_are_kept_in_the_json_and_a_set_written_before_them_reads_with_none()
    {
        let mut set = SheetSet::default();
        let mut sheet = Sheet {
            id: String::from("s1"),
            series: String::from("utilities"),
            ..Sheet::default()
        };
        sheet.viewports.push(Viewport {
            id: String::from("vp1"),
            kind: ViewportKind::KeyPlan,
            series: String::from("utilities"),
            ..Viewport::default()
        });
        sheet.viewports.push(Viewport {
            id: String::from("vp2"),
            kind: ViewportKind::Notes,
            title: String::from("NOTES ON THE CLASSIFICATION"),
            emphasis: String::from("shaded"),
            ..Viewport::default()
        });
        set.sheets.push(sheet);
        let json = must(sheet_set_to_json(&set));
        assert!(contains(&json, "\"series\""));
        assert!(contains(&json, "\"emphasis\""));
        assert_eq!(must(sheet_set_from_json(&json)), set);

        // Of no series, nothing is written: the set reads in an older build
        // exactly as before the members existed.
        let plain = SheetSet {
            sheets: vec![Sheet {
                id: String::from("s1"),
                ..Sheet::default()
            }],
            ..SheetSet::default()
        };
        let json = must(sheet_set_to_json(&plain));
        assert!(!contains(&json, "series"));

        // A set written before the members existed reads as of no series.
        let old = must(sheet_set_from_json(
            "{\"format\": \"katana-sheets\", \"version\": 1, \"sheets\": [{\"id\": \"s1\", \
             \"viewports\": [{\"id\": \"vp1\", \"kind\": \"key_plan\"}, {\"id\": \"vp2\", \
             \"kind\": \"notes\", \"text\": \"old\"}]}]}",
        ));
        assert_eq!(old.sheets[0].series, "");
        assert_eq!(old.sheets[0].viewports[0].series, "");
        assert_eq!(old.sheets[0].viewports[1].emphasis, "");
    }

    #[test]
    fn a_key_plan_of_a_series_outlines_only_that_series_says_sheet_n_and_fits_a_round_scale() {
        // Sheet 1 (series a) has a 100 x 50 mm plan at 1 : 1000 over
        // (500, 500): 100 x 50 m of ground, x 450..550, y 475..525. Sheet 2
        // (series b) has the same far away, over (5000, 5000). Sheet 3's key
        // plan of series a, 80 x 80 mm and automatic, frames sheet 1 alone:
        // centred on (500, 500), needing 1 : 100000 / 80 = 1250 with 4% to
        // spare, 1 : 1300 - a round 1 : 1500, where the ladder's next step
        // is 1 : 2000.
        let rect = Box2::new(Point2::new(0.0, 0.0), Point2::new(100.0, 50.0));
        let key = Viewport {
            id: String::from("vp3"),
            kind: ViewportKind::KeyPlan,
            rect: Box2::new(Point2::new(0.0, 0.0), Point2::new(80.0, 80.0)),
            auto_scale: true,
            auto_centre: true,
            series: String::from("a"),
            ..Viewport::default()
        };
        let set = SheetSet {
            sheets: vec![
                Sheet {
                    id: String::from("s1"),
                    series: String::from("a"),
                    viewports: vec![fixed_plan("vp1", rect, 1000.0, Point2::new(500.0, 500.0))],
                    ..Sheet::default()
                },
                Sheet {
                    id: String::from("s2"),
                    series: String::from("b"),
                    viewports: vec![fixed_plan("vp2", rect, 1000.0, Point2::new(5000.0, 5000.0))],
                    ..Sheet::default()
                },
                Sheet {
                    id: String::from("s3"),
                    series: String::from("a"),
                    viewports: vec![key.clone()],
                    ..Sheet::default()
                },
            ],
            ..SheetSet::default()
        };
        let outlines = key_plan_outlines_in(&set, 2, "a", None);
        assert_eq!(outlines.len(), 1);
        assert_eq!(outlines[0].sheet_id, "s1");
        assert_eq!(outline_caption(&key, &outlines[0]), "Sheet 1");
        assert_eq!(key_plan_outlines_in(&set, 2, "", None).len(), 2);
        let fitted = fit_key_plan(&key, &outlines, &Box2::default());
        assert_eq!(fitted.scale, 1500.0);
        near(fitted.centre.x, 500.0, 1e-9);
        near(fitted.centre.y, 500.0, 1e-9);
        // Without a series, the same outline on the ladder, numbered bare.
        let plain = Viewport {
            series: String::new(),
            ..key.clone()
        };
        assert_eq!(outline_caption(&plain, &outlines[0]), "1");
        assert_eq!(fit_key_plan(&plain, &outlines, &Box2::default()).scale, 2000.0);
    }

    #[test]
    fn a_key_plan_of_a_series_fixed_at_a_round_scale_is_not_reported_as_non_standard() {
        // 1 : 6500 is not on the ladder, and is a round scale: standard for a
        // series' key plan, which fits itself to such scales, and still
        // reported for a key plan of the whole set.
        let mut s = Session::default();
        s.ok("SHEET NEW OVERVIEW");
        s.ok("VIEW ADD 1 key_plan scale=6500 series=utilities");
        assert!(!contains(&s.ok("SHEETS CHECK"), "scale.non-standard"));
        s.ok("VIEW SET vp1 series=\"\"");
        assert!(contains(&s.ok("SHEETS CHECK"), "scale.non-standard"));
        // Nor is a scale between the round ones standard for a series.
        s.ok("VIEW SET vp1 series=utilities scale=6437");
        assert!(contains(&s.ok("SHEETS CHECK"), "scale.non-standard"));
    }

    #[test]
    fn round_scales_go_by_hundreds_then_quarter_thousands_then_half_thousands_then_thousands() {
        // The worked examples: 6437 is between 6000 and 6500 on the 500 steps;
        // 1180 between 1000 and 1250 on the 250 steps.
        assert_eq!(must(round_scale_at_least(6437.0)), 6500.0);
        assert_eq!(must(round_scale_at_least(1180.0)), 1250.0);
        // At or below 1 : 100 the sheet ladder's own steps.
        assert_eq!(must(round_scale_at_least(60.0)), 75.0);
        assert_eq!(must(round_scale_at_least(100.0)), 100.0);
        // Hundreds to 1 : 1000; a step exactly is that step.
        assert_eq!(must(round_scale_at_least(101.0)), 200.0);
        assert_eq!(must(round_scale_at_least(1000.0)), 1000.0);
        assert_eq!(must(round_scale_at_least(1001.0)), 1250.0);
        assert_eq!(must(round_scale_at_least(5000.0)), 5000.0);
        assert_eq!(must(round_scale_at_least(5001.0)), 5500.0);
        assert_eq!(must(round_scale_at_least(19999.0)), 20000.0);
        assert_eq!(must(round_scale_at_least(20001.0)), 21000.0);
        // A rounding past a step is the step.
        assert_eq!(must(round_scale_at_least(6500.000000001)), 6500.0);
        for refused in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(
                round_scale_at_least(refused).map_err(|error| error.code),
                Err(ErrorCode::InvalidArgument)
            );
        }
    }

    #[test]
    fn an_overview_goes_before_its_series_with_its_notes_down_the_left_and_a_key_plan_of_that_series()
    {
        // A cover, then the road in utilities tiles (sheets 2 to 6) and in
        // drainage tiles (7 to 11), five each (the first test's tiles).
        let mut s = diagonal_road();
        offer_notes(&mut s);
        s.ok("SHEET NEW COVER");
        s.ok("GENERATE along alignment=ROAD scale=500 series=utilities hidden=drainage");
        s.ok("GENERATE along alignment=ROAD scale=500 series=drainage hidden=services");
        let steps = s.steps();

        // The drainage overview goes before sheet 7 and becomes sheet 7. Its
        // notes are the defaults the customisation offers, in the default
        // order: the classification, the warnings, the investigation's box.
        // Its key plan frames the five drainage tiles: x -21.25..680.25 and y
        // -6.25..500.5 (the centres above, 96.25 and 62.5 m either side),
        // 701.5 x 506.75 m in its 262 x 250 mm (147..409 x 36..286), which
        // needs 1 : 701500 / 262 = 2677.5, 2784.6 with 4% to spare - a round
        // 1 : 3000, where the ladder would give 1 : 5000.
        let reply = s.ok("GENERATE overview series=drainage hidden=services");
        assert!(
            contains(
                &reply,
                "generated 1 sheet: 7 (the overview of series \"drainage\")\noverview \
                 series=\"drainage\" notes=3 outlines=5 scale=3000"
            ),
            "{reply}"
        );
        assert_eq!(s.steps(), steps + 1);
        assert_eq!(s.document.history().undo_name(), "GENERATE_SHEETS");
        let set = s.set();
        assert_eq!(set.sheets.len(), 12);
        let overview = &set.sheets[6];
        assert_eq!(overview.name, "DRAINAGE OVERVIEW");
        assert_eq!(overview.series, "drainage");
        assert_eq!(set.sheets[7].series, "drainage");
        assert_eq!(set.sheets[5].series, "utilities");

        let key = key_plan(overview);
        assert_eq!(key.series, "drainage");
        assert!(key.auto_scale && key.auto_centre && key.north_arrow && key.scale_bar);
        expect_rect(&key.rect, 147.0, 36.0, 409.0, 286.0);
        assert!(key.hidden_layers.hides("services/water"));

        // The notes, 120 mm wide down the left, top to bottom, the last at
        // the foot of the column.
        let notes: Vec<&Viewport> = overview
            .viewports
            .iter()
            .filter(|viewport| viewport.kind == ViewportKind::Notes)
            .collect();
        assert_eq!(notes.len(), 3);
        assert_eq!(notes[0].title, "NOTES ON THE CLASSIFICATION");
        assert_eq!(notes[0].emphasis, "shaded");
        assert_eq!(notes[1].emphasis, "bold");
        assert_eq!(notes[2].text, "INDICATES EXTENT OF INVESTIGATION");
        assert_eq!(notes[2].emphasis, "boxed-magenta");
        for note in &notes {
            near(note.rect.min.x, 24.0, 1e-9);
            near(note.rect.max.x, 144.0, 1e-9);
        }
        near(notes[0].rect.max.y, 286.0, 1e-9);
        assert!(notes[1].rect.max.y < notes[0].rect.min.y);
        near(notes[2].rect.min.y, 36.0, 1e-9);
        assert!(notes[2].rect.max.y < notes[1].rect.min.y);

        // The key plan outlines the drainage tiles alone, numbered as the
        // whole set numbers them now: sheets 8 to 12 of 12.
        {
            let model = s.document.model();
            let placer = model_placer(model);
            let outlines = key_plan_outlines_in(&set, 6, &key.series, Some(&placer));
            let labels: Vec<&str> =
                outlines.iter().map(|outline| outline.label.as_str()).collect();
            assert_eq!(labels, ["8", "9", "10", "11", "12"]);
            assert_eq!(outline_caption(key, &outlines[0]), "Sheet 8");
            assert_eq!(place_plan_on_sheet(model, &set, 6, key).scale, 3000.0);
        }

        // An overview of the utilities goes before sheet 2, ahead of their
        // tiles, and puts the drainage overview at sheet 8.
        s.ok("GENERATE overview series=utilities notes=site-access scale=6500");
        let set = s.set();
        assert_eq!(set.sheets[1].name, "UTILITIES OVERVIEW");
        assert_eq!(set.sheets[7].name, "DRAINAGE OVERVIEW");
        let key = key_plan(&set.sheets[1]);
        assert!(!key.auto_scale);
        assert_eq!(key.scale, 6500.0);
        let notes: Vec<&Viewport> = set.sheets[1]
            .viewports
            .iter()
            .filter(|viewport| viewport.kind == ViewportKind::Notes)
            .collect();
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].title, "ACCESS");
        // With notes=none the key plan has the whole tiling area.
        s.ok("GENERATE overview series=utilities notes=none");
        expect_rect(&key_plan(&s.set().sheets[1]).rect, 24.0, 36.0, 409.0, 286.0);
    }

    #[test]
    fn an_overview_is_refused_with_no_series_for_a_series_with_no_sheet_and_for_a_note_not_offered()
    {
        let mut s = diagonal_road();
        offer_notes(&mut s);
        s.ok("GENERATE along alignment=ROAD scale=500 series=utilities");
        let steps = s.steps();
        assert_eq!(
            s.refused("GENERATE overview").message,
            "GENERATE overview needs series=: the series whose sheets it shows"
        );
        let unknown = s.refused("GENERATE overview series=drainage");
        assert_eq!(unknown.code, ErrorCode::NotFound);
        assert_eq!(
            unknown.message,
            "no sheet is of that series: the set's series are utilities"
        );
        assert_eq!(unknown.context, "drainage");
        let note = s.refused("GENERATE overview series=utilities notes=plan-warnings,no-such-note");
        assert_eq!(note.code, ErrorCode::NotFound);
        assert!(contains(
            &note.message,
            "the customisation offers no sheet note of that name: it offers sui-classification, \
             plan-warnings, extent-investigation, site-access"
        ));
        assert_eq!(note.context, "no-such-note");
        assert!(contains(
            &s.refused("GENERATE overview series=utilities replace=on").message,
            "it replaces no sheets"
        ));
        assert_eq!(s.set().sheets.len(), 5);
        assert_eq!(s.steps(), steps);

        // With no notes on offer at all, an unasked overview is all key plan.
        let mut bare = diagonal_road();
        bare.ok("GENERATE along alignment=ROAD scale=500 series=utilities");
        assert!(contains(
            &bare.ok("GENERATE overview series=utilities"),
            "notes=0 outlines=5"
        ));
    }
}
