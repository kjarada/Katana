// The label styles and sheet notes a customisation offers (docs/customisation.md, "Label styles
// and sheet notes"), through the CUSTOMISE verbs: what an install adds to the drawing and what
// it keeps, the one undo step it is on a drawing with a history and none on one nobody has
// touched, CUSTOMISE LABELSTYLES, NOTES and NOTE, and the report.
//
// Written for the Rust, with no C++ twin. Every count is by hand from SHEETS and LATER below.

use katana_core::ErrorCode;
use katana_entity::customisation::customisation_from_json;
use katana_entity::{LabelKind, LabelPlacement};

use crate::customisation_support::Scratch;
use crate::verbs_support::{Bare, field, record, typed};

// Two label styles - Service (a point) and Size (a segment, above its line) - and two notes:
// plan-warnings (two lines, plain) and pothole-warning (one line, titled KEY, a warning).
const SHEETS: &str = r#"{
  "format": "katana-customisation", "version": 3, "name": "Sheets",
  "labelStyles": [
    {"name": "Service", "kind": "point", "text": "{prop.utility.owner} - {prop.utility.asset_type}"},
    {"name": "Size", "kind": "segment", "text": "{=prop.utility.diameter * 1000:.0f} mm", "placement": "above"}
  ],
  "sheetNotes": [
    {"name": "plan-warnings", "text": ["NOT ALL PROPERTY CONNECTIONS HAVE BEEN LOCATED.", "ALL UTILITIES ARE QL-B UNLESS OTHERWISE STATED."]},
    {"name": "pothole-warning", "title": "KEY", "emphasis": "warning", "text": ["POTHOLE TO VERIFY."]}
  ]
}"#;

// Service again, worded otherwise, and a third style, Pit; plan-warnings again, one line now.
const LATER: &str = r#"{
  "format": "katana-customisation", "version": 3, "name": "Later",
  "labelStyles": [
    {"name": "Service", "kind": "point", "text": "{prop.utility.owner}"},
    {"name": "Pit", "kind": "point", "text": "PIT {point}"}
  ],
  "sheetNotes": [
    {"name": "plan-warnings", "text": ["SOME CONNECTIONS ARE NOT LOCATED."]}
  ]
}"#;

fn load(session: &mut Bare, scratch: &Scratch, file: &str, text: &str) -> String {
    let path = scratch.write(file, text);
    session.ok(&format!("CUSTOMISE {}", typed(&path)))
}

fn template_of(session: &Bare, name: &str) -> String {
    session
        .document
        .model()
        .label_styles
        .find(name)
        .map_or_else(|| String::from("(none)"), |style| style.text.clone())
}

mod customisation_sheets {
    use super::*;

    #[test]
    fn an_install_adds_the_label_styles_the_drawing_lacks_and_keeps_its_own_of_a_name() {
        let scratch = Scratch::new("sheets-kept");
        let mut session = Bare::default();
        session.ok("LABELSTYLE NEW Service kind=point text={z}");
        let reply = load(&mut session, &scratch, "sheets.customisation.json", SHEETS);
        let added = record(&reply, "labelstyles", 0);
        assert_eq!(field(&added, "added"), "1");
        assert_eq!(field(&added, "kept"), "1");
        // The drawing's own Service is the drawing's; Size is the customisation's.
        assert_eq!(template_of(&session, "Service"), "{z}");
        assert_eq!(
            template_of(&session, "Size"),
            "{=prop.utility.diameter * 1000:.0f} mm"
        );
        // The session offers both as the file has them, whatever the drawing kept.
        let offered = &session.state().label_styles;
        assert_eq!(offered.len(), 2);
        assert_eq!(
            offered[0].text,
            "{prop.utility.owner} - {prop.utility.asset_type}"
        );
        assert_eq!(offered[1].kind, LabelKind::Segment);
        assert_eq!(offered[1].placement, LabelPlacement::Above);

        // A drawing with a history takes them as ONE step of their own, which
        // an undo takes back without taking the customisation with it.
        let history = session.document.history();
        assert_eq!(history.undo_count(), 2);
        assert_eq!(history.undo_name(), "CUSTOMISE_LABEL_STYLES");
        session.ok("UNDO");
        assert_eq!(template_of(&session, "Size"), "(none)");
        assert_eq!(template_of(&session, "Service"), "{z}");
        assert_eq!(session.state().label_styles.len(), 2);
    }

    #[test]
    fn a_drawing_nobody_has_touched_takes_them_with_no_undo_step() {
        let scratch = Scratch::new("sheets-untouched");
        let mut session = Bare::default();
        let reply = load(&mut session, &scratch, "sheets.customisation.json", SHEETS);
        let added = record(&reply, "labelstyles", 0);
        assert_eq!(field(&added, "added"), "2");
        assert_eq!(field(&added, "kept"), "0");
        assert_eq!(session.document.model().label_styles.size(), 2);
        assert!(!session.document.history().can_undo());
        assert!(!session.document.is_modified());
        // And a new drawing starts with them as the first did.
        session.ok("NEW");
        assert_eq!(session.document.model().label_styles.size(), 2);
        assert!(!session.document.history().can_undo());
    }

    #[test]
    fn customise_labelstyles_adds_what_the_drawing_lacks_as_one_step_and_nothing_twice() {
        let scratch = Scratch::new("sheets-again");
        let mut session = Bare::default();
        load(&mut session, &scratch, "sheets.customisation.json", SHEETS);
        session.ok("LABELSTYLE DELETE Size");
        let reply = session.ok("CUSTOMISE LABELSTYLES");
        assert_eq!(reply, "labelstyles added=1 kept=1");
        assert_eq!(
            session.document.history().undo_name(),
            "CUSTOMISE_LABEL_STYLES"
        );
        let steps = session.document.history().undo_count();
        assert_eq!(session.ok("CUSTOMISE LABELSTYLES"), "labelstyles added=0 kept=2");
        assert_eq!(session.document.history().undo_count(), steps);
        assert_eq!(
            session.refused("CUSTOMISE LABELSTYLES now").message,
            "usage: CUSTOMISE LABELSTYLES"
        );
        // A session that offers none adds none, and says so.
        assert_eq!(
            Bare::default().ok("CUSTOMISE LABELSTYLES"),
            "labelstyles added=0 kept=0"
        );
    }

    #[test]
    fn customise_notes_lists_the_notes_and_note_gives_one_its_text_a_line_a_record() {
        let scratch = Scratch::new("sheets-notes");
        let mut session = Bare::default();
        assert_eq!(session.ok("CUSTOMISE NOTES"), "notes count=0");
        load(&mut session, &scratch, "sheets.customisation.json", SHEETS);
        assert_eq!(
            session.ok("CUSTOMISE NOTES"),
            concat!(
                "notes count=2\n",
                "note name=plan-warnings title=\"\" emphasis=\"\" lines=2\n",
                "note name=pothole-warning title=KEY emphasis=warning lines=1"
            )
        );
        assert_eq!(
            session.ok("CUSTOMISE NOTE plan-warnings"),
            concat!(
                "note name=plan-warnings title=\"\" emphasis=\"\" lines=2\n",
                "line text=\"NOT ALL PROPERTY CONNECTIONS HAVE BEEN LOCATED.\"\n",
                "line text=\"ALL UTILITIES ARE QL-B UNLESS OTHERWISE STATED.\""
            )
        );
        // A name is one case by its rule, so it is found in any.
        assert!(
            session
                .ok("CUSTOMISE NOTE Pothole-Warning")
                .ends_with("\nline text=\"POTHOLE TO VERIFY.\"")
        );
        let missing = session.refused("CUSTOMISE NOTE nothing");
        assert_eq!(missing.code, ErrorCode::NotFound);
        assert!(missing.message.contains("CUSTOMISE NOTES"), "{}", missing.describe());
        assert_eq!(
            session.refused("CUSTOMISE NOTE").message,
            "usage: CUSTOMISE NOTE <name>"
        );
        assert_eq!(
            session.refused("CUSTOMISE NOTE plan-warnings pothole-warning").message,
            "usage: CUSTOMISE NOTE <name>"
        );
        assert_eq!(
            session.refused("CUSTOMISE NOTES all").message,
            "usage: CUSTOMISE NOTES"
        );
    }

    #[test]
    fn the_report_says_what_the_customisation_offers_and_says_nothing_of_none() {
        let scratch = Scratch::new("sheets-report");
        let mut session = Bare::default();
        assert!(!session.ok("CUSTOMISE").contains("offers "));
        load(&mut session, &scratch, "sheets.customisation.json", SHEETS);
        let offers = record(&session.ok("CUSTOMISE"), "offers", 0);
        assert_eq!(field(&offers, "labelstyles"), "2");
        assert_eq!(field(&offers, "notes"), "2");
    }

    #[test]
    fn a_later_load_replaces_a_style_and_a_note_of_its_name_where_it_stood() {
        let scratch = Scratch::new("sheets-merge");
        let mut session = Bare::default();
        load(&mut session, &scratch, "sheets.customisation.json", SHEETS);
        let reply = load(&mut session, &scratch, "later.customisation.json", LATER);
        // Service and Size the drawing has already; Pit it takes.
        let added = record(&reply, "labelstyles", 0);
        assert_eq!(field(&added, "added"), "1");
        assert_eq!(field(&added, "kept"), "2");
        let state = session.state();
        let styles: Vec<(&str, &str)> = state
            .label_styles
            .iter()
            .map(|style| (style.name.as_str(), style.text.as_str()))
            .collect();
        assert_eq!(
            styles,
            vec![
                ("Service", "{prop.utility.owner}"),
                ("Size", "{=prop.utility.diameter * 1000:.0f} mm"),
                ("Pit", "PIT {point}"),
            ]
        );
        let notes: Vec<(&str, &str)> = state
            .sheet_notes
            .iter()
            .map(|note| (note.name.as_str(), note.text.as_str()))
            .collect();
        assert_eq!(
            notes,
            vec![
                ("plan-warnings", "SOME CONNECTIONS ARE NOT LOCATED."),
                ("pothole-warning", "POTHOLE TO VERIFY."),
            ]
        );
        // The drawing's Service is still the first load's: the drawing kept it.
        assert_eq!(
            template_of(&session, "Service"),
            "{prop.utility.owner} - {prop.utility.asset_type}"
        );
    }

    #[test]
    fn an_export_of_the_whole_session_writes_its_label_styles_and_notes_back() {
        let scratch = Scratch::new("sheets-export");
        let mut session = Bare::default();
        load(&mut session, &scratch, "sheets.customisation.json", SHEETS);
        let file = scratch.root.join("exported.customisation.json");
        session.ok(&format!("CUSTOMISE EXPORT {}", typed(&file)));
        let bytes = std::fs::read(&file).expect("the export is written");
        let written = customisation_from_json(&bytes)
            .unwrap_or_else(|error| panic!("{}", error.describe()));
        assert!(written.label_styles == session.state().label_styles);
        assert_eq!(written.sheet_notes, session.state().sheet_notes);
        // A PART - the codes alone - offers neither.
        let part = scratch.root.join("codes.customisation.json");
        session.ok(&format!("CUSTOMISE EXPORT {} CODES", typed(&part)));
        let codes = customisation_from_json(&std::fs::read(&part).expect("written"))
            .unwrap_or_else(|error| panic!("{}", error.describe()));
        assert!(codes.label_styles.is_empty());
        assert!(codes.sheet_notes.is_empty());
    }
}
