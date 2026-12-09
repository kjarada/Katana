//! The label styles and sheet notes a customisation offers (docs/customisation.md, "Label styles
//! and sheet notes"): "labelStyles" and "sheetNotes", the members of version 3 of the format -
//! read in their order, written as the layout says and only by a version 3 file, refused in an
//! older one, and each entry held to its rules. An older file still reads.
//!
//! Every expectation is written by hand from those rules; the names are invented. The templates
//! use only the values and steps of label_text.rs.

pub mod customisation_support;

use katana_core::error::ErrorCode;
use katana_entity::customisation::{
    CUSTOMISATION_LABEL_STYLES_VERSION, CUSTOMISATION_SHEET_NOTES_VERSION,
    CUSTOMISATION_VERSION, customisation_to_json, validate_sheet_note_name,
};
use katana_entity::{
    Color, Customisation, CustomisationSheetNote, CustomisationWriteOptions, LabelKind,
    LabelMarker, LabelOrientation, LabelPlacement, LabelStyle,
};

use customisation_support::{expect_names, read_customisation, refusal_of, write_customisation};

fn style(name: &str, kind: LabelKind, text: &str) -> LabelStyle {
    LabelStyle {
        name: String::from(name),
        kind,
        text: String::from(text),
        ..LabelStyle::default()
    }
}

fn note(name: &str, title: &str, emphasis: &str, text: &str) -> CustomisationSheetNote {
    CustomisationSheetNote {
        name: String::from(name),
        title: String::from(title),
        text: String::from(text),
        emphasis: String::from(emphasis),
    }
}

// A version `version` file holding only format, version, name and `members`.
fn version_with(version: i32, members: &str) -> String {
    format!(
        r#"{{"format": "katana-customisation", "version": {version}, "name": "T", {members}}}"#
    )
}

fn version_3_with(members: &str) -> String {
    version_with(3, members)
}

mod customisation_label_styles {
    use super::*;

    #[test]
    fn label_styles_and_sheet_notes_came_with_version_3() {
        assert_eq!(CUSTOMISATION_LABEL_STYLES_VERSION, 3);
        assert_eq!(CUSTOMISATION_SHEET_NOTES_VERSION, 3);
        assert_eq!(CUSTOMISATION_VERSION, 3);
    }

    #[test]
    fn a_version_3_file_offers_its_label_styles_and_notes_in_the_order_it_lists_them() {
        let read = read_customisation(version_3_with(concat!(
            r#""labelStyles": [{"name": "Size", "kind": "segment", "text": "{distance:.2f} m"}, "#,
            r#"{"name": "Spot", "kind": "point", "text": "RL {z:.3f}"}], "#,
            r#""sheetNotes": [{"name": "warnings", "emphasis": "warning", "text": ["ONE.", "TWO."]}, "#,
            r#"{"name": "key", "title": "KEY", "text": ["INDICATES EXTENT"]}]"#
        )));
        assert!(
            read.label_styles
                == vec![
                    style("Size", LabelKind::Segment, "{distance:.2f} m"),
                    style("Spot", LabelKind::Point, "RL {z:.3f}"),
                ]
        );
        assert_eq!(
            read.sheet_notes,
            vec![
                note("warnings", "", "warning", "ONE.\nTWO."),
                note("key", "KEY", "", "INDICATES EXTENT"),
            ]
        );
    }

    // The layout of docs/customisation.md: after "plotFrames" and before
    // "linestyles"; an entry a line, four blanks in; a style's name, kind and
    // text always and the rest only where they differ from the default; a
    // note's text a list of its lines.
    #[test]
    fn label_styles_and_notes_are_written_one_a_line_in_a_version_3_file() {
        let mut size = style("Size", LabelKind::Segment, "{distance:.2f} m\n{bearing:dms}");
        size.placement = LabelPlacement::Above;
        size.minimum_length = 2.5;
        let customisation = Customisation {
            name: String::from("T"),
            label_styles: vec![style("Spot", LabelKind::Point, "RL {z:.3f}"), size],
            sheet_notes: vec![
                note("plan-warnings", "", "", "NOT ALL LOCATED.\nQL-B UNLESS STATED."),
                note("key-red", "KEY", "warning", "POTHOLE FIRST."),
            ],
            ..Customisation::default()
        };
        let written = write_customisation(&customisation);
        assert_eq!(
            written,
            concat!(
                "{\n",
                "  \"format\": \"katana-customisation\",\n",
                "  \"version\": 3,\n",
                "  \"name\": \"T\",\n",
                "  \"labelStyles\": [\n",
                "    {\"name\": \"Spot\", \"kind\": \"point\", \"text\": \"RL {z:.3f}\"},\n",
                "    {\"name\": \"Size\", \"kind\": \"segment\", \"text\": \"{distance:.2f} m\\n{bearing:dms}\", ",
                "\"placement\": \"above\", \"minimumLength\": 2.5}\n",
                "  ],\n",
                "  \"sheetNotes\": [\n",
                "    {\"name\": \"plan-warnings\", \"text\": [\"NOT ALL LOCATED.\", \"QL-B UNLESS STATED.\"]},\n",
                "    {\"name\": \"key-red\", \"title\": \"KEY\", \"emphasis\": \"warning\", \"text\": [\"POTHOLE FIRST.\"]}\n",
                "  ]\n",
                "}\n"
            )
        );
        assert!(read_customisation(&written) == customisation);
    }

    #[test]
    fn every_member_of_a_label_style_reads_back_as_it_was_written() {
        // Every member away from its default, so that none can be lost
        // unseen behind a default that happens to match.
        let everything = LabelStyle {
            name: String::from("Chainages"),
            kind: LabelKind::Chainage,
            text: String::from("{chainage:ch}"),
            text_style: String::from("Notes"),
            paper_height: 2.5,
            placement: LabelPlacement::Below,
            orientation: LabelOrientation::Horizontal,
            offset: 1.5,
            leader: false,
            displace: false,
            priority: 7,
            color: Some(Color::new(255, 0, 0, 255)),
            marker: LabelMarker::Cross,
            marker_size: 2.0,
            minimum_length: 3.5,
            interval: 50.0,
            tick_interval: 25.0,
            tick_length: 2.0,
        };
        let defaults = LabelStyle::default();
        assert_ne!(everything.placement, defaults.placement);
        assert_ne!(everything.marker, defaults.marker);
        let customisation = Customisation {
            name: String::from("T"),
            label_styles: vec![everything],
            ..Customisation::default()
        };
        let written = write_customisation(&customisation);
        for member in [
            "textStyle",
            "paperHeight",
            "placement",
            "orientation",
            "offset",
            "leader",
            "displace",
            "priority",
            "color",
            "marker",
            "markerSize",
            "minimumLength",
            "interval",
            "tickInterval",
            "tickLength",
        ] {
            assert!(written.contains(&format!("\"{member}\": ")), "{member}");
        }
        assert!(read_customisation(&written) == customisation);
    }

    // So that an older build still reads what this one writes, unless it
    // carries what it could not read.
    #[test]
    fn a_customisation_offering_neither_is_written_as_the_older_version_it_needs() {
        let frames_only = read_customisation(version_with(
            2,
            r#""plotFrames": [{"name": "probe_frame"}]"#,
        ));
        assert!(frames_only.label_styles.is_empty());
        assert!(frames_only.sheet_notes.is_empty());
        assert!(write_customisation(&frames_only).contains("\"version\": 2,"));
        let notes_only = Customisation {
            name: String::from("T"),
            sheet_notes: vec![note("n", "", "", "TEXT")],
            ..Customisation::default()
        };
        assert!(write_customisation(&notes_only).contains("\"version\": 3,"));
    }

    #[test]
    fn an_older_file_holding_label_styles_or_notes_is_refused_as_an_older_build_refuses_it() {
        for (version, member, entry) in [
            (2, "labelStyles", r#"[{"name": "S", "kind": "point", "text": "{z}"}]"#),
            (1, "labelStyles", r#"[{"name": "S", "kind": "point", "text": "{z}"}]"#),
            (2, "sheetNotes", r#"[{"name": "n", "text": ["A."]}]"#),
        ] {
            let error = refusal_of(version_with(version, &format!(r#""{member}": {entry}"#)));
            assert_eq!(error.code, ErrorCode::ParseFailure, "{member} {version}");
            assert!(
                error.message.contains(&format!("\"{member}\"")),
                "{}",
                error.describe()
            );
            assert!(error.message.contains("version 3"), "{}", error.describe());
            assert!(
                error.message.contains(&format!("version {version}")),
                "{}",
                error.describe()
            );
        }
    }

    #[test]
    fn a_label_style_needs_its_name_kind_and_text_and_no_member_the_format_lacks() {
        let kindless = refusal_of(version_3_with(
            r#""labelStyles": [{"name": "S", "text": "{z}"}]"#,
        ));
        assert_eq!(kindless.code, ErrorCode::ParseFailure);
        expect_names(&kindless, "labelStyles[0] \"S\"", "kind");

        let textless = refusal_of(version_3_with(
            r#""labelStyles": [{"name": "S", "kind": "point"}]"#,
        ));
        expect_names(&textless, "labelStyles[0] \"S\"", "text");

        // The project's own spelling is "color", and "colour" is a typo here.
        let unknown = refusal_of(version_3_with(
            r##""labelStyles": [{"name": "S", "kind": "point", "text": "{z}", "colour": "#FF0000"}]"##,
        ));
        assert_eq!(unknown.code, ErrorCode::ParseFailure);
        expect_names(&unknown, "labelStyles[0] \"S\"", "colour");

        let kind = refusal_of(version_3_with(
            r#""labelStyles": [{"name": "S", "kind": "spot", "text": "{z}"}]"#,
        ));
        expect_names(&kind, "labelStyles[0] \"S\"", "kind");

        let colour = refusal_of(version_3_with(
            r#""labelStyles": [{"name": "S", "kind": "point", "text": "{z}", "color": "red"}]"#,
        ));
        expect_names(&colour, "labelStyles[0] \"S\"", "color");
    }

    // The check LABELSTYLE NEW holds a style to, in the file: a point has no
    // chainage, so the template could never print.
    #[test]
    fn a_label_style_whose_template_cannot_print_is_refused_by_the_reader_and_the_writer() {
        let read = refusal_of(version_3_with(
            r#""labelStyles": [{"name": "S", "kind": "point", "text": "CH {chainage}"}]"#,
        ));
        assert_eq!(read.code, ErrorCode::InvalidArgument);
        assert!(
            read.message.starts_with("labelStyles[0] \"S\": "),
            "{}",
            read.describe()
        );

        let written = customisation_to_json(
            &Customisation {
                name: String::from("T"),
                label_styles: vec![style("S", LabelKind::Point, "CH {chainage}")],
                ..Customisation::default()
            },
            &CustomisationWriteOptions::default(),
        )
        .expect_err("a style the reader refuses is not written");
        assert_eq!(written.code, ErrorCode::InvalidArgument);
        assert!(written.message.starts_with("labelStyles[0] \"S\": "));
    }

    #[test]
    fn two_label_styles_or_two_notes_of_one_name_are_refused_naming_the_other() {
        let styles = refusal_of(version_3_with(concat!(
            r#""labelStyles": [{"name": "S", "kind": "point", "text": "{z}"}, "#,
            r#"{"name": "S", "kind": "segment", "text": "{distance}"}]"#
        )));
        assert_eq!(styles.code, ErrorCode::InvalidArgument);
        assert!(
            styles.message.starts_with("labelStyles[1] \"S\": "),
            "{}",
            styles.describe()
        );
        assert!(styles.message.contains("labelStyles[0]"), "{}", styles.describe());

        let notes = refusal_of(version_3_with(
            r#""sheetNotes": [{"name": "n", "text": ["A."]}, {"name": "n", "text": ["B."]}]"#,
        ));
        assert_eq!(notes.code, ErrorCode::InvalidArgument);
        assert!(notes.message.starts_with("sheetNotes[1] \"n\": "));
        assert!(notes.message.contains("sheetNotes[0]"), "{}", notes.describe());
    }

    #[test]
    fn a_sheet_note_is_refused_for_a_bad_name_an_emphasis_outside_the_set_or_no_text() {
        let name = refusal_of(version_3_with(
            r#""sheetNotes": [{"name": "Plan Warnings", "text": ["A."]}]"#,
        ));
        assert_eq!(name.code, ErrorCode::InvalidArgument);
        expect_names(&name, "sheetNotes[0] \"Plan Warnings\"", "name");

        let emphasis = refusal_of(version_3_with(
            r#""sheetNotes": [{"name": "n", "emphasis": "sparkly", "text": ["A."]}]"#,
        ));
        assert_eq!(emphasis.code, ErrorCode::InvalidArgument);
        expect_names(&emphasis, "sheetNotes[0] \"n\"", "emphasis");

        let empty = refusal_of(version_3_with(r#""sheetNotes": [{"name": "n", "text": []}]"#));
        assert_eq!(empty.code, ErrorCode::InvalidArgument);
        expect_names(&empty, "sheetNotes[0] \"n\"", "text");

        let not_lines = refusal_of(version_3_with(
            r#""sheetNotes": [{"name": "n", "text": "A."}]"#,
        ));
        assert_eq!(not_lines.code, ErrorCode::ParseFailure);
        expect_names(&not_lines, "sheetNotes[0] \"n\"", "text");

        // Each of the six looks reads.
        for look in ["", "bold", "shaded", "warning", "boxed-magenta", "boxed-green"] {
            let read = read_customisation(version_3_with(&format!(
                r#""sheetNotes": [{{"name": "n", "emphasis": "{look}", "text": ["A."]}}]"#
            )));
            assert_eq!(read.sheet_notes[0].emphasis, look);
        }
    }

    #[test]
    fn a_sheet_note_name_is_a_lower_case_word_of_at_most_64_bytes() {
        let longest = "a".repeat(64);
        for good in ["a", "plan-warnings", "extent_2", longest.as_str()] {
            assert!(validate_sheet_note_name(good).is_ok(), "{good}");
        }
        let too_long = "a".repeat(65);
        for bad in [
            "",
            "Plan-warnings",
            "2-notes",
            "-notes",
            "plan warnings",
            "plan/warnings",
            "pl\u{e4}n",
            too_long.as_str(),
        ] {
            let error = validate_sheet_note_name(bad).expect_err(bad);
            assert_eq!(error.code, ErrorCode::InvalidArgument, "{bad}");
        }
    }
}
