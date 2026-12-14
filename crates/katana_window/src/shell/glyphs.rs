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

/// A rule: any of `words` in the text (case aside) gives `icon`. A word is found where a word
/// starts and ends - with one of ENDINGS after it ("plan" in "plans", "label" in "labelling"), or
/// any ending for a stem written with a `*` ("utilit*" in "utilities") - so "log" is not found in
/// "logo", nor "tin" in "tint".
struct Rule {
    words: &'static [&'static str],
    icon: &'static str,
}

const fn rule(words: &'static [&'static str], icon: &'static str) -> Rule {
    Rule { words, icon }
}

/// What may follow a rule's word for the text still to be that word: a plural, a tense, a
/// doubled consonant's -ing.
const ENDINGS: &[&str] = &[
    "", "s", "es", "d", "ed", "n", "ing", "ting", "ning", "ling", "led", "er", "ers", "ion",
    "ions", "al", "ly",
];

/// A heading's or a tab's subject. In order: the particular first.
const SUBJECTS: &[Rule] = &[
    rule(&["plan set", "planset"], "UtilityPlanSet"),
    rule(&["title block", "title frame", "frame"], "Sheets"),
    rule(&["revision"], "Revisions"),
    rule(&["sign-off", "sign off", "signoff", "signature", "approv*"], "SignOff"),
    rule(&["key plan", "overview"], "ViewPlan"),
    rule(&["arrange", "line the notes", "apart", "spread", "align"], "ArrangeLeaders"),
    rule(&["apply to", "scope", "for selection", "selected"], "SelectAll"),
    rule(&["only those that match", "filter", "match"], "ViewLayersFiltered"),
    rule(&["attribute template", "template"], "Attributes"),
    rule(&["attribute", "propert*", "field", "definition"], "Properties"),
    rule(&["leader", "callout"], "LeaderManager"),
    rule(&["balloon", "number"], "LeadersForSelection"),
    rule(&["label"], "LabelStyles"),
    rule(&["dimension"], "DimensionStyles"),
    rule(&["note", "text", "font", "word"], "TextStyles"),
    rule(&["current", "what is active", "active"], "Current"),
    rule(&["layer"], "LayersPanel"),
    rule(&["clearance"], "UtilityClearance"),
    rule(&["verify", "verification"], "UtilityVerify"),
    rule(&["schedule"], "UtilitySchedule"),
    rule(&["regrade", "quality level"], "UtilityRegrade"),
    rule(&["service", "utilit*", "drainage", "pipe", "pipeline", "pit"], "UtilityDraw"),
    rule(&["check", "problem", "issue", "validat*"], "UtilityCheck"),
    rule(&["contour"], "TerrainContours"),
    rule(&["drape"], "TerrainDrape"),
    rule(&["viewshed", "line of sight"], "TerrainViewshed"),
    rule(&["volume", "cut", "fill"], "Volumes"),
    rule(&["long section", "profile", "elevation"], "ViewElevation"),
    rule(&["cross section", "typical section", "section"], "ViewSection"),
    rule(&["level book", "levelling"], "SurveyLevelBook"),
    rule(&["height", "level"], "SurfaceLevels"),
    rule(&["surface", "tin", "triangle", "face"], "SurfacesPanel"),
    rule(&["corridor"], "Corridor"),
    rule(&["component", "course", "pavement"], "RoadTemplate"),
    rule(&["superelevation", "crossfall"], "RoadModel"),
    rule(&["alignment", "chainage", "station", "pis"], "AlignmentManager"),
    rule(&["road", "kerb", "barrier"], "RoadModel"),
    rule(&["traverse", "adjust*", "correction", "a-priori", "standard deviation", "misclose"], "SurveyTraverse"),
    rule(&["legal description", "parcel", "lot"], "SurveyParcelReport"),
    rule(&["code", "coding"], "FormatSurveyCodes"),
    rule(&["linework", "string"], "SurveyLinework"),
    rule(&["survey", "point", "shot", "control"], "SurveyPointManager"),
    rule(&["symbol"], "FormatSymbols"),
    rule(&["hatch", "pattern"], "FormatStyles"),
    rule(&["colour", "color"], "LayerColour"),
    rule(&["style", "linestyle", "linetype", "appearance", "look", "weight"], "FormatStyles"),
    rule(&["coordinate", "crs", "datum", "projection", "zone", "geoid"], "ProjectCrs"),
    rule(&["photograph", "imagery", "online", "provider", "service area"], "OnlineData"),
    rule(&["logo", "picture", "image", "photo"], "Picture"),
    rule(&["point cloud", "cloud", "lidar"], "ImportPointCloud"),
    rule(&["raster", "dem", "grid", "elevation model", "sample", "sampling"], "Dem"),
    rule(&["statement", "sql", "query", "queries"], "GisSql"),
    rule(&["buffer", "dissolve", "overlay", "clip", "gis", "vector", "feature"], "GisFormats"),
    rule(&["boundary", "boundaries", "region", "inside", "within", "polygon", "area"], "Boundary"),
    rule(&["sheet", "viewport"], "Sheets"),
    rule(&["plot", "paper", "print", "pdf", "page"], "Plot"),
    rule(&["scale"], "PaperScale"),
    rule(&["unit"], "Units"),
    rule(&["plan"], "ViewPlan"),
    rule(&["3d", "camera", "perspective"], "View3D"),
    rule(&["preview"], "LayerVisible"),
    rule(&["view", "display", "show", "visib*"], "ViewKind"),
    rule(&["mesh", "ifc", "bim", "object"], "RoadObjects"),
    rule(&["table", "row", "column"], "Table"),
    rule(&["statist*", "count", "tally"], "Statistics"),
    rule(&["step", "argument", "sequence"], "Steps"),
    rule(&["algorithm", "method", "build"], "Processing"),
    rule(&["placement", "position", "place", "alongside", "shift", "move"], "Move"),
    rule(&["modify", "edit"], "GlobalModify"),
    rule(&["import", "source", "input", "read", "file"], "Import"),
    rule(&["export", "output", "write", "save"], "Export"),
    rule(&["updates", "download", "version"], "Download"),
    rule(&["keyboard", "shortcut", "key"], "Keyboard"),
    rule(&["script"], "RunScript"),
    rule(&["command", "reply", "log", "history"], "CommandLine"),
    rule(&["result", "report", "summary", "measure", "quantit*"], "DrawingSummary"),
    rule(&["geometry", "shape", "vertex", "vertices", "line", "polyline"], "Polyline"),
    rule(&["what is drawn", "draw", "drafting", "entity", "entities"], "Polyline"),
    rule(&["project"], "Sheets"),
    rule(&["customis*", "library", "libraries", "built-in", "kept", "editor"], "FormatStyles"),
    rule(&["start screen", "at start"], "StartScreen"),
    rule(&["setting", "option", "general", "preference", "advanced"], "Settings"),
    rule(&["suggest*", "hint", "idea"], "Suggest"),
    rule(&["help", "about", "documentation", "manual", "guide"], "Help"),
];

/// A button's verb, matched before its subject.
const VERBS: &[Rule] = &[
    rule(&["close", "cancel", "dismiss"], "Close"),
    rule(&["run line", "run in command line"], "CommandLine"),
    rule(&["preview"], "LayerVisible"),
    rule(&["delete", "remove", "erase", "clear", "purge", "discard"], "Erase"),
    rule(&["rename", "move to"], "Rename"),
    rule(&["align", "spread", "arrange"], "ArrangeLeaders"),
    rule(&["move up", "up"], "ArrowUp"),
    rule(&["move down", "down"], "ArrowDown"),
    rule(&["new", "add", "create", "insert"], "LayerNew"),
    rule(&["import", "load"], "Import"),
    rule(&["export"], "Export"),
    rule(&["download", "fetch", "check for updates", "updates"], "Download"),
    rule(&["save", "store", "keep", "update"], "Save"),
    rule(&["open", "browse", "choose"], "Open"),
    rule(&["select", "pick", "from selection", "put selection"], "Select"),
    rule(&["undo", "revert"], "Undo"),
    rule(&["redo"], "Redo"),
    rule(&["search", "find"], "Search"),
    rule(&["zoom", "frame", "go to"], "ZoomTo"),
    rule(&["refresh", "reload", "again", "recount"], "Refresh"),
    rule(&["reset", "restore", "default"], "ResetLayout"),
    rule(&["copy", "duplicate"], "Copy"),
    rule(&["hold", "lock", "release", "unlock"], "LayerLocked"),
    rule(&["isolate", "hide others", "hide"], "ViewLayersFiltered"),
    rule(&["show all"], "LayerVisible"),
    rule(&["detach", "unlink"], "ViewUnlinked"),
    rule(&["attach", "link"], "ViewLinked"),
    rule(&["describe", "information", "info"], "DatasetInfo"),
    rule(&["skip"], "Skip"),
    rule(&["ok", "done", "accept", "confirm"], "Tick"),
    rule(&["help"], "Help"),
];

/// A button that only says it does the dialog's work (Run, Make ..., Apply): its subject's icon
/// when it names one ("Make Plan Set"), else the work done; one that only sets or takes what is
/// shown (Set, Use), the tick.
const GENERIC: &[Rule] = &[
    rule(
        &["run", "compute", "generate", "build", "apply", "make", "draw", "measure", "execute", "start"],
        "Processing",
    ),
    rule(&["set", "use"], "Tick"),
];

/// Whether `word` stands in `text` (lower case) as a word: where a word starts, and followed by
/// one of ENDINGS and then no more of a word - or by anything, for a stem ending in `*`.
fn has_word(text: &str, word: &str) -> bool {
    let (word, stem) = match word.strip_suffix('*') {
        Some(stem) => (stem, true),
        None => (word, false),
    };
    if word.is_empty() {
        return false;
    }
    let mut from = 0;
    while let Some(found) = text[from..].find(word) {
        let at = from + found;
        let starts = !text[..at].chars().next_back().is_some_and(char::is_alphanumeric);
        let rest = &text[at + word.len()..];
        let tail: String = rest.chars().take_while(|c| c.is_alphanumeric()).collect();
        if starts && (stem || ENDINGS.contains(&tail.as_str())) {
            return true;
        }
        from = at + word.len();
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
        // A word's endings, not another word that begins as it does: "logo" is no log, "tint"
        // no TIN; a stem takes any ending.
        assert!(has_word("labelling", "label"));
        assert!(!has_word("logo", "log"));
        assert!(!has_word("tint", "tin"));
        assert!(has_word("utilities", "utilit*"));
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
        // Subjects the probe of every dialog found with none (2026-12-14).
        assert_eq!(heading_icon("Statistics"), Some("Statistics"));
        assert_eq!(heading_icon("Tables"), Some("Table"));
        assert_eq!(heading_icon("Revisions"), Some("Revisions"));
        assert_eq!(heading_icon("Sign-offs"), Some("SignOff"));
        assert_eq!(heading_icon("Level book"), Some("SurveyLevelBook"));
        assert_eq!(heading_icon("Heights"), Some("SurfaceLevels"));
        // No clear subject: no icon.
        assert_eq!(heading_icon("Second"), None);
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
        assert_eq!(button_icon("OK"), Some("Tick"));
        assert_eq!(button_icon("No Logo"), Some("Picture"), "not the command log");
        assert_eq!(button_icon("Update Rule"), Some("Save"), "a rule changed, not a download");
        assert_eq!(button_icon("Run Line"), Some("CommandLine"));
        assert_eq!(button_icon("Move Up"), Some("ArrowUp"));
        assert_eq!(button_icon("Count Again"), Some("Refresh"));
        assert_eq!(heading_icon("Linework"), Some("SurveyLinework"));
        assert_eq!(button_icon("Gibberish"), None);
    }
}
