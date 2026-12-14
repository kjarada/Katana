//! Which icon a dialog's or a panel's words go with: a section's heading, a tab's title, a button's
//! text (the owner, 2026-12-14: the panels were "very boring with only text ... add icons in all
//! panels to make it easier for the user to understand the panel, maybe add colors too").
//!
//! One catalogue, read by the shared parts every dialog is drawn with - shell::dialog's `section`,
//! drive::controls' `tabs`, `button` and `primary` - so every dialog and panel has its icons at
//! once, and a new one has them without a line of its own. The icons are the window's set
//! (crate::icons), each in its discipline's colour (docs/desktop.md, "The icons' colours"), so a
//! heading's icon also says, by its colour, which part of the work it belongs to: a survey heading
//! green, a plotting one orange.
//!
//! The words are matched in order, the first rule that matches winning, case aside: the more
//! particular before the general ("plan set" before "plan", "title block" before "block"). A
//! heading no rule matches has no icon, which is right for a heading of no clear subject; a caller
//! that knows better names its icon (`shell::dialog::section_icon`). Buttons are matched first by
//! their verb (Close, Preview, Delete), then as a heading is, and a button that only does the
//! work (Run, Make, Apply) by its subject before the generic icon.
//!
//! Rejected: an icon argument on each of the some 280 calls, which a new dialog would leave out;
//! and an icon in every form row's label, which would put a picture beside every field and make a
//! form harder to read, not easier.

/// A rule: any of `words` in the text (whole words or the start of one, case aside) gives `icon`.
struct Rule {
    words: &'static [&'static str],
    icon: &'static str,
}

const fn rule(words: &'static [&'static str], icon: &'static str) -> Rule {
    Rule { words, icon }
}

/// A heading's or a tab's subject. In order: the particular first.
const SUBJECTS: &[Rule] = &[
    rule(&["plan set", "planset"], "UtilityPlanSet"),
    rule(&["title block", "title frame", "frame"], "Sheets"),
    rule(&["key plan", "overview"], "ViewPlan"),
    rule(&["arrange", "line the notes", "apart", "spread", "align"], "ArrangeLeaders"),
    rule(&["apply to", "scope", "for selection", "selected"], "SelectAll"),
    rule(&["only those that match", "filter", "match"], "ViewLayersFiltered"),
    rule(&["attribute template", "template"], "Attributes"),
    rule(&["attribute", "propert", "field"], "Properties"),
    rule(&["leader", "callout"], "LeaderManager"),
    rule(&["balloon", "number"], "LeadersForSelection"),
    rule(&["label"], "LabelStyles"),
    rule(&["dimension"], "DimensionStyles"),
    rule(&["note", "text", "font", "word"], "TextStyles"),
    rule(&["layer"], "LayersPanel"),
    rule(&["clearance"], "UtilityClearance"),
    rule(&["verify", "verification"], "UtilityVerify"),
    rule(&["schedule"], "UtilitySchedule"),
    rule(&["regrade", "quality level"], "UtilityRegrade"),
    rule(&["service", "utilit", "drainage", "pipe", "pit"], "UtilityDraw"),
    rule(&["check", "problem", "validat"], "UtilityCheck"),
    rule(&["contour"], "TerrainContours"),
    rule(&["volume", "cut", "fill"], "Volumes"),
    rule(&["long section", "profile", "elevation"], "ViewElevation"),
    rule(&["cross section", "section"], "ViewSection"),
    rule(&["surface", "tin", "triangle"], "SurfacesPanel"),
    rule(&["corridor"], "Corridor"),
    rule(&["alignment", "chainage", "station"], "AlignmentManager"),
    rule(&["road", "kerb", "barrier"], "RoadModel"),
    rule(&["traverse"], "SurveyTraverse"),
    rule(&["level book", "levelling"], "SurveyLevelBook"),
    rule(&["code", "coding"], "FormatSurveyCodes"),
    rule(&["survey", "point", "shot", "control"], "SurveyPointManager"),
    rule(&["symbol"], "FormatSymbols"),
    rule(&["hatch"], "FormatStyles"),
    rule(&["colour", "color"], "LayerColour"),
    rule(&["style", "linestyle", "linetype", "appearance", "look", "weight"], "FormatStyles"),
    rule(&["coordinate", "crs", "datum", "projection", "zone", "geoid"], "ProjectCrs"),
    rule(&["photograph", "imagery", "online", "provider", "service area"], "OnlineData"),
    rule(&["point cloud", "cloud", "lidar"], "ImportPointCloud"),
    rule(&["raster", "dem", "grid", "elevation model"], "Dem"),
    rule(&["buffer", "dissolve", "overlay", "clip", "gis", "vector", "feature"], "GisFormats"),
    rule(&["sheet", "viewport"], "Sheets"),
    rule(&["plot", "paper", "print", "pdf", "page"], "Plot"),
    rule(&["scale"], "PaperScale"),
    rule(&["plan"], "ViewPlan"),
    rule(&["3d", "camera", "perspective"], "View3D"),
    rule(&["view", "display", "show", "visib"], "ViewKind"),
    rule(&["mesh", "ifc", "bim", "object"], "RoadObjects"),
    rule(&["import", "source", "input", "read", "file"], "Import"),
    rule(&["export", "output", "write", "save"], "Export"),
    rule(&["update", "download", "version"], "Download"),
    rule(&["keyboard", "shortcut", "key"], "Keyboard"),
    rule(&["script"], "RunScript"),
    rule(&["command", "reply", "log", "history"], "CommandLine"),
    rule(&["result", "report", "summary", "measure", "quantit"], "DrawingSummary"),
    rule(&["geometry", "shape", "vertex", "vertices", "line", "polyline"], "Polyline"),
    rule(&["what is drawn", "draw", "drafting", "entity", "entities"], "Polyline"),
    rule(&["customis", "library", "libraries"], "FormatStyles"),
    rule(&["setting", "option", "general", "preference", "start"], "Settings"),
    rule(&["help", "about"], "Help"),
];

/// A button's verb, matched before its subject.
const VERBS: &[Rule] = &[
    rule(&["close", "cancel", "dismiss"], "Close"),
    rule(&["preview"], "LayerVisible"),
    rule(&["delete", "remove", "erase", "clear", "purge"], "Erase"),
    rule(&["rename", "move to"], "Rename"),
    rule(&["new", "add", "create", "insert"], "LayerNew"),
    rule(&["import", "load"], "Import"),
    rule(&["export"], "Export"),
    rule(&["save", "store", "keep"], "Save"),
    rule(&["open", "browse", "choose", "pick"], "Open"),
    rule(&["undo", "revert"], "Undo"),
    rule(&["redo"], "Redo"),
    rule(&["zoom", "frame", "find", "go to"], "ZoomTo"),
    rule(&["reset", "restore", "default"], "ResetLayout"),
    rule(&["copy", "duplicate"], "Copy"),
    rule(&["download", "update", "fetch"], "Download"),
    rule(&["help"], "Help"),
];

/// A button that only says it does the dialog's work (Run, Make ..., Apply): its subject's icon
/// when it names one ("Make Plan Set"), else this.
const GENERIC: &[Rule] = &[rule(
    &["run", "compute", "generate", "build", "apply", "make", "draw", "measure"],
    "Processing",
)];

/// Whether `word` stands in `text` (lower case) where a word starts: "plan" in "plans" and "the
/// plan", not in "explanation".
fn has_word(text: &str, word: &str) -> bool {
    let mut from = 0;
    while let Some(found) = text[from..].find(word) {
        let at = from + found;
        let starts = at == 0
            || !text[..at]
                .chars()
                .next_back()
                .is_some_and(char::is_alphanumeric);
        if starts {
            return true;
        }
        from = at + word.len().max(1);
        if from >= text.len() {
            break;
        }
    }
    false
}

fn first_match(rules: &[Rule], text: &str) -> Option<&'static str> {
    let text = text.replace('&', "").to_lowercase();
    rules
        .iter()
        .find(|rule| rule.words.iter().any(|word| has_word(&text, word)))
        .map(|rule| rule.icon)
}

/// The icon of a heading or a tab whose words are `title`; None for one of no clear subject.
pub fn heading_icon(title: &str) -> Option<&'static str> {
    first_match(SUBJECTS, title)
}

/// The icon of a button whose words are `text`: by its verb, else by its subject, else - for a
/// button that only does the work - the generic one; None for a button of none ("OK", "...").
pub fn button_icon(text: &str) -> Option<&'static str> {
    first_match(VERBS, text)
        .or_else(|| heading_icon(text))
        .or_else(|| first_match(GENERIC, text))
}

#[cfg(test)]
mod tests {
    use super::{button_icon, has_word, heading_icon};

    #[test]
    fn a_word_is_found_where_a_word_starts_not_inside_another() {
        assert!(has_word("plans", "plan"));
        assert!(has_word("the plan set", "plan set"));
        assert!(!has_word("explanation", "plan"));
        assert!(!has_word("", "plan"));
    }

    #[test]
    fn the_particular_subject_wins_over_the_general() {
        // The headings of the two dialogs the owner showed (Leaders' Arrange tab, Make Utility
        // Plan Set).
        assert_eq!(heading_icon("Line the notes up"), Some("ArrangeLeaders"));
        assert_eq!(heading_icon("Keep the notes apart"), Some("ArrangeLeaders"));
        assert_eq!(heading_icon("Number the balloons again"), Some("LeadersForSelection"));
        assert_eq!(heading_icon("Apply to"), Some("SelectAll"));
        assert_eq!(heading_icon("Only those that match (optional)"), Some("ViewLayersFiltered"));
        assert_eq!(heading_icon("What is drawn"), Some("Polyline"));
        assert_eq!(heading_icon("Plans"), Some("ViewPlan"));
        assert_eq!(heading_icon("Title block"), Some("Sheets"));
        assert_eq!(heading_icon("Attribute Template"), Some("Attributes"));
        assert_eq!(heading_icon("For Selection"), Some("SelectAll"));
        // No clear subject: no icon.
        assert_eq!(heading_icon("Advanced"), None);
    }

    #[test]
    fn a_button_is_known_by_its_verb_first() {
        assert_eq!(button_icon("Close"), Some("Close"));
        assert_eq!(button_icon("Preview"), Some("LayerVisible"));
        assert_eq!(button_icon("Make Plan Set"), Some("UtilityPlanSet"));
        assert_eq!(button_icon("Run"), Some("Processing"));
        assert_eq!(button_icon("Spread Overlapping Notes"), Some("ArrangeLeaders"));
        assert_eq!(button_icon("Renumber Balloons"), Some("LeadersForSelection"));
        assert_eq!(button_icon("Align Selected Leaders"), Some("ArrangeLeaders"));
        assert_eq!(button_icon("OK"), None);
    }
}
