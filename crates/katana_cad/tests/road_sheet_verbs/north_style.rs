// (Rust only) A plan's north arrow style on the command line
// (docs/plotting.md, "The north arrow"; sheet_verbs.rs, north_arrow.rs):
// VIEW SET northstyle=mga|plain|frame, one step, its reply naming what the
// arrow will carry - the MGA zone and GDA mark read from the project's
// coordinate system, or "Grid North" off MGA - a view on the utility frame
// following the frame's MGA arrow until it chooses another, and a style that
// is not one refused by name.
//
// The codes are the EPSG register's: EPSG:7856 is "GDA2020 / MGA zone 56",
// EPSG:28355 "GDA94 / MGA zone 55", EPSG:4326 "WGS 84" (geographic). The
// plan's rectangle is the built-in frame's tiling area, 24..409 x 36..286 mm,
// as the sheet verbs' own cases have it.

use katana_cad::CustomisationOrigin;
use katana_cad::plotting::north_arrow::{NorthStyle, effective_north_style};
use katana_core::ErrorCode;
use katana_entity::{Customisation, CustomisationPlotFrame};

use crate::{Session, contains};

const UTILITY_FRAME: &str = "nsw_a3_utility_cross_section";

// The project's coordinate system, stored as the project stores it
// (project_crs.rs): set directly, so no PROJ database is read.
fn in_system(session: &mut Session, system: &str) {
    let mut metadata = session.document.metadata().clone();
    metadata.coordinate_system = String::from(system);
    session.document.set_metadata(metadata);
}

// A session whose customisation offers the utility frame, installed as a load
// is (an invented customisation; the frame is the one compiled in).
fn offering_the_utility_frame() -> Session {
    let mut session = Session::default();
    let customisation = Customisation {
        name: String::from("Probe"),
        plot_frames: vec![CustomisationPlotFrame {
            name: String::from(UTILITY_FRAME),
        }],
        ..Customisation::default()
    };
    session
        .document
        .install_customisation(customisation, CustomisationOrigin::Loaded, false)
        .unwrap_or_else(|error| panic!("{}", error.describe()));
    session
}

// A sheet with a plan, vp1, in a project in `system`.
fn plan_in(system: &str) -> Session {
    let mut s = Session::default();
    in_system(&mut s, system);
    s.ok("SHEET NEW PLAN");
    s.ok("VIEW ADD 1 plan");
    s
}

mod north_style {
    use super::*;

    #[test]
    fn northstyle_mga_is_one_step_and_its_reply_names_the_projects_zone_and_datum() {
        let mut s = plan_in("EPSG:7856");
        let steps = s.steps();
        assert_eq!(
            s.ok("VIEW SET vp1 northstyle=mga"),
            concat!(
                "view id=vp1 kind=plan rect=24,36,409,286 scale=auto centre=auto rotation=0 ",
                "north=on scalebar=on grid=none gridinterval=auto northstyle=mga locked=off\n",
                "north view=vp1 style=mga from=view label=\"MGA Zone 56\" datum=\"GDA 2020\""
            )
        );
        assert_eq!(s.steps(), steps + 1);
        assert_eq!(s.document.history().undo_name(), "EDIT_VIEWPORT");
        assert_eq!(
            s.set().sheets[0].viewports[0].north_style,
            Some(NorthStyle::Mga)
        );
        // Listed as it was set.
        assert!(contains(&s.ok("VIEW LIST"), "northstyle=mga"));
    }

    #[test]
    fn a_gda94_zone_is_named_with_a_gda_94_mark() {
        let mut s = Session::default();
        in_system(&mut s, "EPSG:28355");
        s.ok("SHEET NEW PLAN");
        let reply = s.ok("VIEW ADD 1 plan northstyle=MGA");
        assert!(
            contains(
                &reply,
                "\nnorth view=vp1 style=mga from=view label=\"MGA Zone 55\" datum=\"GDA 94\""
            ),
            "{reply}"
        );
    }

    #[test]
    fn a_project_off_mga_or_in_no_system_is_labelled_grid_north_with_no_mark() {
        for system in ["EPSG:4326", ""] {
            let mut s = plan_in(system);
            let reply = s.ok("VIEW SET vp1 northstyle=mga");
            assert!(
                contains(
                    &reply,
                    "\nnorth view=vp1 style=mga from=view label=\"Grid North\" datum=none"
                ),
                "{system:?}: {reply}"
            );
        }
    }

    #[test]
    fn a_view_on_the_utility_frame_follows_its_mga_arrow_until_it_chooses_another() {
        let mut s = offering_the_utility_frame();
        in_system(&mut s, "EPSG:7856");
        s.ok("SHEET NEW PLAN");
        s.ok(&format!("SHEET SET 1 frame={UTILITY_FRAME}"));
        s.ok("VIEW ADD 1 plan");
        let offered = s.document.customisation_state().plot_frames.clone();
        let set = s.set();
        let view = &set.sheets[0].viewports[0];
        assert_eq!(view.north_style, None);
        assert_eq!(
            effective_north_style(view, &set.sheets[0], Some(offered.as_slice())),
            NorthStyle::Mga
        );

        let plain = s.ok("VIEW SET vp1 northstyle=plain");
        let lines: Vec<&str> = plain.lines().collect();
        assert_eq!(lines.len(), 2, "{plain}");
        assert!(contains(lines[0], "northstyle=plain"), "{plain}");
        assert_eq!(lines[1], "north view=vp1 style=plain from=view");

        // Back to the frame's: nothing chosen, and the reply says whose style it is.
        let back = s.ok("VIEW SET vp1 northstyle=Frame");
        let lines: Vec<&str> = back.lines().collect();
        assert_eq!(lines.len(), 2, "{back}");
        assert!(!contains(lines[0], "northstyle="), "{back}");
        assert_eq!(
            lines[1],
            "north view=vp1 style=mga from=frame label=\"MGA Zone 56\" datum=\"GDA 2020\""
        );
        assert_eq!(s.set().sheets[0].viewports[0].north_style, None);
    }

    #[test]
    fn a_style_that_is_not_one_is_refused_by_name_and_changes_nothing() {
        let mut s = plan_in("EPSG:7856");
        s.ok(r#"VIEW ADD 1 notes text="SITE NOTES""#);
        let steps = s.steps();
        let refused = s.refused("VIEW SET vp1 northstyle=foo");
        assert_eq!(refused.code, ErrorCode::InvalidArgument);
        assert_eq!(refused.message, "northstyle= is plain, mga or frame");
        assert_eq!(refused.context, "northstyle=foo");
        // Only a plan or a key plan has a north arrow.
        assert_eq!(
            s.refused("VIEW SET vp2 northstyle=mga").message,
            "northstyle= is for plan and key_plan views, not notes"
        );
        assert_eq!(s.steps(), steps);
        assert_eq!(s.set().sheets[0].viewports[0].north_style, None);
        // HELP names the option and its values.
        assert!(contains(
            &katana_cad::plotting::sheet_verbs::sheet_verb_help(),
            "northstyle=plain|mga|frame"
        ));
    }
}
