//! What the NSW customisation offers its utility plans (docs/customisation.md, "Label styles and
//! sheet notes"): the label styles a service's boxed leader is written with and the blocks of
//! text its sheets carry. Read from the committed file itself, so that these run whether or not
//! the build compiled it in; reading it runs the format's checks, every template's among them.
//!
//! Written for the Rust, with no C++ twin. The names, kinds, emphases and line counts are those
//! the file was written with (the owner's plan wording), counted by hand.

use katana_cad::utilities::utility_drawing::keys;
use katana_entity::customisation::customisation_from_json;
use katana_entity::label_text::check_label_template;
use katana_entity::{Customisation, LabelKind, LabelPlacement};

const NSW_FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../resources/customisation/nsw.customisation.json"
);

fn nsw() -> Customisation {
    let bytes = std::fs::read(NSW_FILE).unwrap_or_else(|error| panic!("{NSW_FILE}: {error}"));
    customisation_from_json(&bytes).unwrap_or_else(|error| panic!("{}", error.describe()))
}

mod builtin_sheets {
    use super::*;

    // Holds only once the template functions the styles use (if, first,
    // before, fixed, replace and the comparisons; docs/annotation.md) are in
    // the expression language: before that the file is refused as a whole.
    #[test]
    fn the_nsw_customisation_offers_three_utility_label_styles_whose_templates_can_print() {
        let nsw = nsw();
        let offered: Vec<(&str, LabelKind)> = nsw
            .label_styles
            .iter()
            .map(|style| (style.name.as_str(), style.kind))
            .collect();
        assert_eq!(
            offered,
            vec![
                ("NSW Utility Service", LabelKind::Point),
                ("NSW Drainage Pipe", LabelKind::Point),
                ("NSW Pipe Diameter", LabelKind::Segment),
            ]
        );
        for style in &nsw.label_styles {
            if let Err(error) = check_label_template(&style.text, style.kind) {
                panic!("{}: {}", style.name, error.describe());
            }
        }
        // A service's leader: owner and type, then material and size, then the
        // depths and the quality level - three lines, reading the keys a drawn
        // run carries.
        let service = &nsw.label_styles[0];
        assert_eq!(service.text.split('\n').count(), 3);
        for key in [
            keys::OWNER,
            keys::ASSET_TYPE,
            keys::MATERIAL,
            keys::DIAMETER,
            keys::DEPTHS,
            keys::DEPTH_MIN,
            keys::DEPTH_MAX,
            keys::QUALITY_LEVEL,
        ] {
            let field = format!("prop.{key}");
            assert!(service.text.contains(&field), "{field}");
        }
        assert_eq!(nsw.label_styles[1].text, service.text);
        // The diameter along a drainage pipe, beside it.
        let diameter = &nsw.label_styles[2];
        assert_eq!(diameter.placement, LabelPlacement::Above);
        assert!(diameter.text.contains(&format!("prop.{}", keys::DIAMETER)));
    }

    #[test]
    fn the_nsw_customisation_offers_six_sheet_notes_by_the_names_a_sheet_looks_them_up_by() {
        let nsw = nsw();
        let offered: Vec<(&str, &str, usize)> = nsw
            .sheet_notes
            .iter()
            .map(|note| {
                (
                    note.name.as_str(),
                    note.emphasis.as_str(),
                    note.text.split('\n').count(),
                )
            })
            .collect();
        // The looks are the reference deliverable's overview: the
        // classification notes on a grey ground, the two statements in bold
        // black, the pothole warning in red, the two keys in boxes.
        assert_eq!(
            offered,
            vec![
                ("sui-classification", "shaded", 17),
                ("plan-warnings", "bold", 2),
                ("pothole-warning", "warning", 1),
                ("extent-investigation", "boxed-magenta", 1),
                ("extent-potholing", "boxed-green", 1),
                ("plan-notes", "", 3),
            ]
        );
        let warnings = &nsw.sheet_notes[1];
        assert_eq!(warnings.title, "");
        assert_eq!(
            warnings.text,
            "NOT ALL PROPERTY CONNECTIONS HAVE BEEN LOCATED.\nALL UTILITIES ARE QL-B UNLESS \
             OTHERWISE STATED."
        );
        assert_eq!(
            nsw.sheet_notes[0].title,
            "NOTES ON AS 5488.1:2022 CLASSIFICATION OF SUBSURFACE UTILITY INFORMATION (SUI)"
        );
        assert_eq!(nsw.sheet_notes[5].title, "NOTES");
        // The three notes are numbered, each its own line.
        for (line, number) in nsw.sheet_notes[5].text.split('\n').zip(["1. ", "2. ", "3. "]) {
            assert!(line.starts_with(number), "{line}");
        }
    }
}
