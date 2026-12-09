// (Rust only) UTILITY PLANSET: the lines a utility plan set is made of
// (utilities/plan_set.rs; docs/subsurface_utilities.md, "A plan set in one
// step"), worked out from the drawing and listed by PREVIEW. Running them is
// the front ends' (the session's run_line, the window's script runner), and
// the cli test cli.utility_planset_* runs them whole.

use katana_cad::utilities::plan_set::{
    PlanSetRequest, corridor_along, corridor_through, plan_set_lines, plan_set_request,
};
use katana_core::ErrorCode;
use katana_geometry::Point2;

use crate::{Session, contains, strings};

// Two drawn services on utilities/... and one drainage run, beside the
// survey's own source layer, with a label style for each series.
fn drawn() -> Session {
    let mut s = Session::default();
    for line in [
        "LAYER NEW \"SURVEY SERVICES\"",
        "LAYER SET \"SURVEY SERVICES\"",
        "PLINE 0,0 300,0",
        "LAYER NEW utilities/water/QL-B",
        "LAYER SET utilities/water/QL-B",
        "PLINE 0,0 100,0 200,0",
        "PLINE 0,10 3,10",
        "LAYER NEW drainage/stormwater/QL-C",
        "LAYER SET drainage/stormwater/QL-C",
        "PLINE 0,-10 300,-10",
        "LAYER SET 0",
        "LABELSTYLE NEW svc kind=point text={layer}",
        "LABELSTYLE NEW pipe kind=point text={layer}",
    ] {
        s.ok(line);
    }
    s
}

fn request(words: &str) -> PlanSetRequest {
    let mut args = strings(&["PLANSET"]);
    args.extend(words.split(' ').filter(|w| !w.is_empty()).map(String::from));
    plan_set_request(&args).unwrap_or_else(|error| panic!("{}", error.describe()))
}

mod utility_plan_set {
    use super::*;

    #[test]
    fn the_corridor_runs_along_the_points_principal_axis_a_margin_past_the_last() {
        // Points along y = x / 2 (direction (2, 1)/sqrt 5): from (0, 0) to (100, 50),
        // 111.803 m, plus 5 m each way.
        let points = [Point2::new(0.0, 0.0), Point2::new(50.0, 25.0), Point2::new(100.0, 50.0)];
        let (from, to) = corridor_through(&points, 5.0).expect("a corridor");
        let unit = (2.0 / 5f64.sqrt(), 1.0 / 5f64.sqrt());
        let (a, b) = if from.x < to.x { (from, to) } else { (to, from) };
        assert!((a.x + 5.0 * unit.0).abs() < 1e-9 && (a.y + 5.0 * unit.1).abs() < 1e-9, "{a:?}");
        assert!(
            (b.x - 100.0 - 5.0 * unit.0).abs() < 1e-9 && (b.y - 50.0 - 5.0 * unit.1).abs() < 1e-9,
            "{b:?}"
        );
        // One point, or one place twice, has no axis.
        assert!(corridor_through(&[Point2::new(1.0, 1.0)], 5.0).is_none());
        assert!(corridor_through(&[Point2::new(1.0, 1.0), Point2::new(1.0, 1.0)], 5.0).is_none());
    }

    #[test]
    fn a_corridor_along_a_straight_job_is_its_axis_and_one_along_a_job_that_turns_bends_at_the_turn()
    {
        let straight: Vec<Point2> = (0..=50).map(|i| Point2::new(20.0 * f64::from(i), 0.0)).collect();
        let along = corridor_along(&straight, 5.0, 62.5).expect("a corridor");
        assert_eq!(along.len(), 2, "{along:?}");
        let (from, to) = corridor_through(&straight, 5.0).expect("an axis");
        assert!(along[0].distance_to(from) < 1e-9 && along[1].distance_to(to) < 1e-9, "{along:?}");

        // An L: 1 km east, then 1 km north. The straight axis runs across the
        // corner's diagonal, 700 m from the turn; the bending one turns within
        // fifty metres of it.
        let mut turning: Vec<Point2> = (0..=100).map(|i| Point2::new(10.0 * f64::from(i), 0.0)).collect();
        turning.extend((1..=100).map(|i| Point2::new(1000.0, 10.0 * f64::from(i))));
        let bent = corridor_along(&turning, 5.0, 62.5).expect("a corridor");
        assert!(bent.len() >= 3, "{bent:?}");
        let corner = Point2::new(1000.0, 0.0);
        assert!(bent.iter().any(|p| p.distance_to(corner) < 50.0), "{bent:?}");
        assert!(bent[0].distance_to(Point2::new(0.0, 0.0)) < 100.0, "{bent:?}");
        assert!(bent[bent.len() - 1].distance_to(Point2::new(1000.0, 1000.0)) < 100.0, "{bent:?}");
    }

    #[test]
    fn the_lines_note_each_series_outline_the_extent_and_tile_both_series_hiding_the_other() {
        let s = drawn();
        let set = plan_set_lines(
            &s.document,
            &request("servicestyle=svc drainagestyle=pipe imagery=nsw-spatial"),
            true,
        )
        .unwrap_or_else(|error| panic!("{}", error.describe()));
        let all = set.lines.join("\n");
        // At 1:500, every 100 m and none under 5 m (the defaults' 0.2 and 0.01 of the scale),
        // and no note repeated within half of every=.
        assert!(
            contains(
                &all,
                "LEADER FOR LAYERS utilities labelstyle=svc callout=box every=100 minlength=5 \
                 repeat=50 spread=on slide=on WHERE TYPE=polyline"
            ),
            "{all}"
        );
        assert!(contains(&all, "LAYER SET annotation/drainage"), "{all}");
        assert!(
            contains(&all, "LEADER FOR LAYERS drainage labelstyle=pipe callout=box every=40 "),
            "{all}"
        );
        assert!(
            contains(
                &all,
                "GIS BUFFER LAYERS utilities,drainage distance=2 dissolve TO LAYER \
                 extent/investigation WHERE TYPE=polyline"
            ),
            "{all}"
        );
        // The photograph over the runs' box (0..300, -10..10) and half a 125 m tile round it,
        // then faded.
        assert!(
            contains(&all, "ONLINE IMPORT nsw-spatial imagery area=-62.5,-72.5,362.5,72.5"),
            "{all}"
        );
        assert!(contains(&all, "REFS REMOVE IMAGERY\nONLINE IMPORT"), "{all}");
        assert!(contains(&all, "REFS OPACITY IMAGERY 0.45"), "{all}");
        // A corridor of its own, through the runs (corridor_through, tested above).
        assert!(contains(&all, "ALIGN NEW planset "), "{all}");
        // The services' plans hide the survey's own layer, the drainage, its notes and the
        // extent; the drainage's hide the services and theirs.
        assert!(
            contains(
                &all,
                "GENERATE along alignment=planset scale=500 overlap=10 series=utilities \
                 hidden=\"0,SURVEY SERVICES,extent/investigation,drainage,annotation/drainage\" \
                 alignments=off pointmarks=off replace=on"
            ),
            "{all}"
        );
        assert!(
            contains(&all, "series=drainage hidden=\"0,SURVEY SERVICES,extent/investigation,utilities,annotation/utilities\""),
            "{all}"
        );
        assert!(contains(&all, "GENERATE overview series=utilities"), "{all}");
        assert!(contains(&all, "GENERATE overview series=drainage"), "{all}");
        assert!(set.notes.is_empty(), "{:?}", set.notes);

        // Without a window the photograph is left out, and said so.
        let headless =
            plan_set_lines(&s.document, &request("servicestyle=svc drainagestyle=pipe imagery=nsw-spatial"), false)
                .unwrap_or_else(|error| panic!("{}", error.describe()));
        assert!(!headless.lines.iter().any(|line| line.starts_with("ONLINE")));
        assert!(headless.notes.iter().any(|note| contains(note, "ONLINE runs in the window")));
    }

    #[test]
    fn preview_lists_the_lines_and_runs_none_and_a_run_without_a_front_end_is_refused() {
        let mut s = drawn();
        let steps = s.steps();
        let reply = s.ok("UTILITY PLANSET servicestyle=svc drainagestyle=pipe PREVIEW");
        assert!(reply.starts_with("planset lines="), "{reply}");
        assert!(contains(&reply, "line n=1 text=\"ANNOSCALE 500\""), "{reply}");
        assert_eq!(s.steps(), steps, "a preview is no step");
        let refused = s.refused("UTILITY PLANSET servicestyle=svc drainagestyle=pipe");
        assert_eq!(refused.code, ErrorCode::Unsupported);
    }

    #[test]
    fn a_plan_set_is_refused_with_no_services_a_style_it_lacks_or_an_unknown_corridor() {
        let s = drawn();
        let none = plan_set_lines(&s.document, &request("services=gas servicestyle=svc"), true)
            .expect_err("nothing under gas");
        assert_eq!(none.code, ErrorCode::NotFound);
        let style = plan_set_lines(&s.document, &request("servicestyle=nosuch"), true)
            .expect_err("no such style");
        assert!(contains(&style.message, "servicestyle="), "{}", style.message);
        let corridor =
            plan_set_lines(&s.document, &request("servicestyle=svc drainagestyle=pipe alignment=MC9"), true)
                .expect_err("no such alignment");
        assert_eq!(corridor.code, ErrorCode::NotFound);
        // A drainage layer with nothing drawn leaves that series out, and says so.
        let lone = plan_set_lines(&s.document, &request("drainage=sewer servicestyle=svc"), true)
            .unwrap_or_else(|error| panic!("{}", error.describe()));
        assert!(!lone.lines.iter().any(|line| contains(line, "series=sewer")));
        assert!(lone.notes.iter().any(|note| contains(note, "services' series only")));
        // Options are refused by name.
        let mut args = strings(&["PLANSET", "colour=red"]);
        args.push(String::from("fade=2"));
        assert!(plan_set_request(&args).is_err());
        assert!(plan_set_request(&strings(&["PLANSET", "fade=2"])).is_err());
    }
}
