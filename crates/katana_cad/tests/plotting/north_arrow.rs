// (Rust only) A plan's north arrow styles (docs/plotting.md, "The north
// arrow"; north_arrow.rs): the words the MGA style prints, read from the
// project's coordinate system; a view's own style or its sheet's frame's; and
// the style kept in the set's JSON.
//
// The codes are the EPSG register's: "GDA2020 / MGA zone 46" to "zone 59" are
// EPSG:7846 to 7859, "GDA94 / MGA zone 48" to "zone 58" EPSG:28348 to 28358
// (the zones project_crs.rs offers, 7800 + zone and 28300 + zone). EPSG:4326
// is WGS 84 and EPSG:7844 GDA2020, both geographic; EPSG:32756 is WGS 84 /
// UTM zone 56S, EPSG:9473 and EPSG:3577 the two Australian Albers - none of
// them an MGA zone.

use katana_cad::plotting::frame::{
    BUILT_IN_FRAME_ID, built_in_frame, compiled_in_frame, parse_frame,
};
use katana_cad::plotting::north_arrow::{
    GRID_NORTH, GdaDatum, NorthStyle, NorthWords, effective_north_style, epsg_code_of,
    north_words, sheet_north_style,
};
use katana_cad::plotting::sheet_json::{sheet_set_from_json, sheet_set_to_json};
use katana_cad::plotting::{Frame, Sheet, SheetSet, Viewport, ViewportKind};
use katana_core::ErrorCode;
use katana_entity::CustomisationPlotFrame;

// The frame of the owner's utility plans, compiled in beside the default.
const UTILITY_FRAME: &str = "nsw_a3_utility_cross_section";

fn words(label: &str, datum: Option<GdaDatum>) -> NorthWords {
    NorthWords {
        label: String::from(label),
        datum,
    }
}

fn sheet_in(frame: &str) -> Sheet {
    Sheet {
        id: String::from("s1"),
        frame: String::from(frame),
        ..Sheet::default()
    }
}

fn plan(id: &str, style: Option<NorthStyle>) -> Viewport {
    Viewport {
        id: String::from(id),
        kind: ViewportKind::Plan,
        north_arrow: true,
        north_style: style,
        ..Viewport::default()
    }
}

fn offering_the_utility_frame() -> Vec<CustomisationPlotFrame> {
    vec![CustomisationPlotFrame {
        name: String::from(UTILITY_FRAME),
    }]
}

fn compiled(name: &str) -> &'static Frame {
    match compiled_in_frame(name) {
        Some(Ok(frame)) => frame,
        Some(Err(error)) => panic!("{}", error.describe()),
        None => panic!("{name} is not compiled in"),
    }
}

// A frame description with nothing drawn, and `member` (a JSON member and its
// comma, or nothing) at its top.
fn described(member: &str) -> String {
    format!(
        r#"{{{member} "user_slots": [], "sheet": {{"width_mm": 420, "height_mm": 297,
            "margins_mm": {{"left": 23, "right": 10, "top": 10, "bottom": 35}},
            "viewport_tbf": {{"x0": 23, "y0": 35, "x1": 410, "y1": 287}},
            "drawing_border_tbf": {{"x0": 21, "y0": 34, "x1": 411, "y1": 289}},
            "title_block_tbf": {{"x0": 21, "y0": 9, "x1": 411, "y1": 34}},
            "sheet_edge_tbf": {{"x0": 0, "y0": 0, "x1": 420, "y1": 297}}}},
            "cells": [], "entities": []}}"#
    )
}

mod north_arrow {
    use super::*;

    // ---- the words ---------------------------------------------------------------------

    #[test]
    fn a_gda2020_mga_zone_is_named_with_a_gda_2020_mark() {
        assert_eq!(
            north_words("EPSG:7856"),
            words("MGA Zone 56", Some(GdaDatum::Gda2020))
        );
        assert_eq!(GdaDatum::Gda2020.text(), "GDA 2020");
        assert_eq!(GdaDatum::Gda2020.year(), "2020");
        // The register's first and last GDA2020 zones.
        assert_eq!(north_words("EPSG:7846").label, "MGA Zone 46");
        assert_eq!(north_words("EPSG:7859").label, "MGA Zone 59");
    }

    #[test]
    fn a_gda94_mga_zone_is_named_with_a_gda_94_mark() {
        assert_eq!(
            north_words("EPSG:28355"),
            words("MGA Zone 55", Some(GdaDatum::Gda94))
        );
        assert_eq!(GdaDatum::Gda94.text(), "GDA 94");
        assert_eq!(GdaDatum::Gda94.year(), "94");
        assert_eq!(north_words("EPSG:28348").label, "MGA Zone 48");
        assert_eq!(north_words("EPSG:28358").label, "MGA Zone 58");
    }

    #[test]
    fn a_system_that_is_not_an_mga_zone_is_grid_north_with_no_mark() {
        let grid = words("Grid North", None);
        assert_eq!(GRID_NORTH, "Grid North");
        for system in [
            "EPSG:4326",
            "EPSG:7844",
            "EPSG:32756",
            "EPSG:9473",
            "EPSG:3577",
            // The codes either side of each run of zones.
            "EPSG:7845",
            "EPSG:7860",
            "EPSG:28347",
            "EPSG:28359",
        ] {
            assert_eq!(north_words(system), grid, "{system}");
        }
    }

    #[test]
    fn no_system_or_one_without_a_code_is_grid_north_and_no_zone_is_guessed() {
        let grid = words("Grid North", None);
        for system in [
            "",
            "   ",
            // WKT and a PROJ string of zone 56 with no code: read without
            // PROJ they name no code, and the zone is not read from the words.
            "PROJCS[\"GDA2020 / MGA zone 56\",UNIT[\"metre\",1]]",
            "+proj=utm +zone=56 +south +ellps=GRS80",
            "MGA Zone 56",
            "EPSG:",
            "EPSG:78x6",
            "EPSG:-7856",
            "ESRI:7856",
        ] {
            assert_eq!(north_words(system), grid, "{system:?}");
        }
    }

    #[test]
    fn the_code_is_read_as_the_project_stores_it_or_as_a_person_types_it() {
        assert_eq!(epsg_code_of("EPSG:7856"), Some(7856));
        assert_eq!(epsg_code_of("epsg:7856"), Some(7856));
        assert_eq!(epsg_code_of("  EPSG: 28355 "), Some(28355));
        assert_eq!(epsg_code_of("7856"), Some(7856));
        assert_eq!(epsg_code_of(""), None);
        assert_eq!(epsg_code_of("EPSG:"), None);
        // More digits than any code: not read, rather than wrapped to another.
        assert_eq!(epsg_code_of("EPSG:99999999999"), None);
        assert_eq!(north_words("epsg:7856").label, "MGA Zone 56");
        assert_eq!(north_words("28356").label, "MGA Zone 56");
    }

    // ---- the frame's style -------------------------------------------------------------

    #[test]
    fn the_utility_frame_draws_the_mga_arrow_and_the_default_frame_the_plain_one() {
        assert_eq!(compiled(UTILITY_FRAME).north_style, NorthStyle::Mga);
        let default = built_in_frame()
            .as_ref()
            .unwrap_or_else(|error| panic!("{}", error.describe()));
        assert_eq!(default.north_style, NorthStyle::Plain);
        assert_eq!(compiled(BUILT_IN_FRAME_ID).north_style, NorthStyle::Plain);
    }

    #[test]
    fn a_frame_description_may_give_its_north_style_and_an_unknown_one_is_refused() {
        let read = |member: &str| {
            parse_frame(&described(member)).unwrap_or_else(|error| panic!("{}", error.describe()))
        };
        assert_eq!(read(r#""north_style": "mga","#).north_style, NorthStyle::Mga);
        assert_eq!(read(r#""north_style": "plain","#).north_style, NorthStyle::Plain);
        // A frame written before the member: plain, as every frame was.
        assert_eq!(read("").north_style, NorthStyle::Plain);
        let refused =
            parse_frame(&described(r#""north_style": "compass","#)).expect_err("not a style");
        assert_eq!(refused.code, ErrorCode::ParseFailure);
        assert!(refused.message.contains("plain or mga"), "{}", refused.message);
        assert_eq!(refused.context, "compass");
    }

    #[test]
    fn a_view_that_chooses_no_style_follows_the_frame_its_sheet_is_drawn_in() {
        let offered = offering_the_utility_frame();
        let utility = sheet_in(UTILITY_FRAME);
        assert_eq!(
            sheet_north_style(&utility, Some(offered.as_slice())),
            NorthStyle::Mga
        );
        // What is offered not known: a compiled-in frame is drawn as itself.
        assert_eq!(sheet_north_style(&utility, None), NorthStyle::Mga);
        assert_eq!(
            effective_north_style(&plan("vp1", None), &utility, Some(offered.as_slice())),
            NorthStyle::Mga
        );
        // A view's own choice wins on either frame.
        assert_eq!(
            effective_north_style(
                &plan("vp1", Some(NorthStyle::Plain)),
                &utility,
                Some(offered.as_slice())
            ),
            NorthStyle::Plain
        );
        let standard = sheet_in(BUILT_IN_FRAME_ID);
        assert_eq!(
            effective_north_style(&plan("vp1", None), &standard, None),
            NorthStyle::Plain
        );
        assert_eq!(
            effective_north_style(&plan("vp1", Some(NorthStyle::Mga)), &standard, None),
            NorthStyle::Mga
        );
    }

    #[test]
    fn a_sheet_not_drawn_in_the_utility_frame_gives_the_plain_arrow() {
        // Not offered by the customisation in use: the default frame stands in
        // for it (resolve_sheet_frame), and the default's arrow is plain.
        assert_eq!(
            sheet_north_style(&sheet_in(UTILITY_FRAME), Some(&[][..])),
            NorthStyle::Plain
        );
        // No frame; portrait paper, which has none; a frame Katana has not got.
        assert_eq!(sheet_north_style(&sheet_in(""), None), NorthStyle::Plain);
        let portrait = Sheet {
            landscape: false,
            ..sheet_in(UTILITY_FRAME)
        };
        assert_eq!(sheet_north_style(&portrait, None), NorthStyle::Plain);
        assert_eq!(
            sheet_north_style(&sheet_in("no_such_frame"), None),
            NorthStyle::Plain
        );
    }

    // ---- the JSON ----------------------------------------------------------------------

    #[test]
    fn a_chosen_style_survives_the_json_and_a_view_without_one_writes_nothing() {
        let mut set = SheetSet::default();
        set.sheets.push(Sheet {
            viewports: vec![
                plan("vp1", Some(NorthStyle::Mga)),
                plan("vp2", Some(NorthStyle::Plain)),
                plan("vp3", None),
            ],
            ..sheet_in(BUILT_IN_FRAME_ID)
        });
        let json = sheet_set_to_json(&set).unwrap_or_else(|error| panic!("{}", error.describe()));
        assert!(json.contains(r#""north_style":"mga""#), "{json}");
        assert!(json.contains(r#""north_style":"plain""#), "{json}");
        // The view that follows its frame writes no member.
        assert_eq!(json.matches("north_style").count(), 2, "{json}");
        let back = sheet_set_from_json(&json).unwrap_or_else(|error| panic!("{}", error.describe()));
        assert!(back == set);
        assert_eq!(back.sheets[0].viewports[2].north_style, None);
    }

    #[test]
    fn a_set_written_before_the_style_reads_as_following_the_frame_which_is_plain() {
        let set = sheet_set_from_json(
            r#"{"format":"katana-sheets","version":1,"sheets":[{"id":"s1","viewports":[{"id":"vp1","kind":"plan","north_arrow":true}]}]}"#,
        )
        .unwrap_or_else(|error| panic!("{}", error.describe()));
        let view = &set.sheets[0].viewports[0];
        assert_eq!(view.north_style, None);
        assert_eq!(
            effective_north_style(view, &set.sheets[0], None),
            NorthStyle::Plain
        );
    }

    #[test]
    fn a_north_style_the_reader_does_not_know_is_refused() {
        let refused = sheet_set_from_json(
            r#"{"format":"katana-sheets","version":1,"sheets":[{"viewports":[{"kind":"plan","north_style":"compass"}]}]}"#,
        )
        .expect_err("not a style");
        assert_eq!(refused.code, ErrorCode::ParseFailure);
    }
}
