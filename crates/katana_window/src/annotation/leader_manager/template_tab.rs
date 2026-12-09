//! The Leaders manager's Attribute Template tab (Annotate > Leader Manager...; docs/annotation.md,
//! "Attribute leaders"): build a template from what the data carries, see what it says for each
//! entity, keep it by name, and make a leader to every entity a scope and filter take.
//!
//! ```text
//! Saved template   a label style - the named, saved, undoable template a leader can read live
//!                  (labelstyle=); chosen, its template is loaded to edit; Save writes LABELSTYLE
//!                  NEW (the first label kind whose check takes the template) or LABELSTYLE SET,
//!                  Delete LABELSTYLE DELETE
//! Template         the template, with buttons that add the pieces of an expression
//!                  (template_expression.rs): a calculated field {=, + - x / ( ), if( and
//!                  first( with a comma, & to join, a
//!                  blank as text, a format and the field's end, a new line
//! Attributes       every value a template can name across the entities taken (cad's
//!                  data_values: how many have it, the first one's), double-clicked into the
//!                  template - as a bare name inside an open {=
//! Preview          what each entity's leader would say, or why it gets none (cad's
//!                  preview_leaders_for, the code LEADER FOR makes them with)
//! Make Leaders     LEADER FOR template="..." | labelstyle=name angle= length= <scope>, one step
//! ```
//!
//! As the rest of the manager, it changes nothing itself: Save, Delete and Make Leaders build the
//! line a person would type and hand it to the window's one executor; the tables are read-only
//! helpers' answers. Rejected: a template library of its own beside the label styles - a second
//! named table, saved and undone its own way, where a label style already is one a leader reads.

use egui::{RichText, Ui};
use katana_cad::Document;
use katana_cad::annotation::leader_edit::{
    LeaderChange, LeaderNote, LeaderNoteKind, LeadersForOptions, data_values, preview_leaders_for,
};
use katana_cad::annotation::leader_presets::leader_context;
use katana_core::{Error, ErrorCode, Result};
use katana_entity::EntityId;
use katana_entity::annotation::LabelKind;
use katana_entity::entity::to_string;
use katana_entity::label_text::check_label_template;
use katana_entity::leader_values::check_leader_template;
use katana_math::numerics::{DEG_TO_RAD, RAD_TO_DEG};

use super::{
    BODY_WIDTH, FOR_ANGLE, FOR_LENGTH, LeaderAlong, NoteSpread, describe, insert_value_name,
    leaders_for_line_along, matched, note_word, plain_word,
};
use crate::annotation::dialog_support::{TableLook, spin_value, table_look};
use crate::annotation::form_widgets::{button, check};
use crate::customisation::scope_filter_widget::WIDGET_WIDTH;
use crate::customisation::{ScopeChoice, ScopeFilterWidget};
use crate::dialog_layout as layout;
use crate::drive::controls::{self, Choice, SpinRange, TextOptions};
use crate::shell::dialog;
use crate::theme::palette;

/// Model metres along a line, for every= and minlength=: 0 is off; a kilometre is more than any
/// sheet's width at the scales a plan set is drawn at.
const ALONG_METRES: SpinRange = SpinRange::new(0.0, 1000.0, 5.0, 1).with_suffix(" m");

/// The kinds a saved template is tried as, in order: a label style has a kind, and its template
/// is checked against what that kind of label offers. Point first: the common values and every
/// attribute (prop.NAME) are a point label's, which is what an attribute template mostly reads.
const SAVE_KINDS: [LabelKind; 5] = [
    LabelKind::Point,
    LabelKind::Segment,
    LabelKind::Arc,
    LabelKind::Area,
    LabelKind::Chainage,
];

/// The first item of the saved templates box: the template in the editor is a new one.
const NEW_TEMPLATE: &str = "(new template)";

/// How many entities are previewed: a person reads a screenful, and each is worked out in full.
pub(super) const PREVIEW_READ: usize = 200;

/// The formats the End field button closes a field with: what it shows, and the step it writes.
const FORMATS: [(&str, &str); 7] = [
    ("As it is", ""),
    ("0 decimals", ".0f"),
    ("1 decimal", ".1f"),
    ("2 decimals", ".2f"),
    ("3 decimals", ".3f"),
    ("Upper case", "upper"),
    ("Lower case", "lower"),
];

/// The builder's buttons: object name, what it says, its tooltip, and what it adds to the end of
/// the template.
const PIECES: [(&str, &str, &str, &str); 13] = [
    (
        "leaderTemplateCalculate",
        "Calculate {=",
        "Open a calculated field: values, numbers and the operators beside it, then End field",
        "{=",
    ),
    ("leaderTemplateAdd", "+", "Add", " + "),
    ("leaderTemplateSubtract", "-", "Subtract", " - "),
    ("leaderTemplateMultiply", "x", "Multiply", " * "),
    ("leaderTemplateDivide", "/", "Divide", " / "),
    ("leaderTemplateBracketOpen", "(", "Open a bracket", "("),
    ("leaderTemplateBracketClose", ")", "Close a bracket", ")"),
    (
        "leaderTemplateIf",
        "if(",
        "Choose between two values: if(test, then, else), the test a comparison \
         (= <> < > <= >=)",
        "if(",
    ),
    (
        "leaderTemplateFirst",
        "first(",
        "The first of its values the entity has: first(prop.a, 'none') falls back rather \
         than drop the line",
        "first(",
    ),
    (
        "leaderTemplateComma",
        ", next",
        "Separate a function's values",
        ", ",
    ),
    (
        "leaderTemplateJoin",
        "& join",
        "Join the values either side as text, inside a calculated field",
        " & ",
    ),
    (
        "leaderTemplateSpace",
        "' ' blank",
        "A blank as text, to join between two values",
        "' '",
    ),
    (
        "leaderTemplateNewLine",
        "New line",
        "Start the note's next line",
        "\n",
    ),
];

/// What a button asked for, done by the manager after the frame drew it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TemplatePressed {
    Save,
    Delete,
}

/// The tab's state (see the module comment).
pub(super) struct TemplateTab {
    pub(super) scope: ScopeFilterWidget,
    pub(super) scope_report: String,
    taken_text: String,
    /// Whether the scope takes anything and the template makes a leader for it: Make Leaders'
    /// state.
    pub(super) ready: bool,
    saved: Vec<String>,
    saved_choice: Choice,
    pub(super) name: String,
    pub(super) text: String,
    format: Choice,
    pub(super) live: bool,
    /// Make Leaders keeps the notes apart (spread=), on to begin with: a template applied to many
    /// entities close together otherwise writes notes over each other.
    pub(super) spread: bool,
    pub(super) angle: f64,
    pub(super) length: f64,
    /// Model metres, 0 off: a leader each this far along a long line (every=), as a plan set
    /// labels a main once on each sheet.
    pub(super) every: f64,
    /// Model metres, 0 off: lines shorter get none (minlength=).
    pub(super) min_length: f64,
    /// Model metres, 0 off: a note saying what one made this near says is not made (repeat=).
    pub(super) repeat: f64,
    check: String,
    check_error: bool,
    attributes: Vec<Vec<String>>,
    attributes_current: Option<usize>,
    attributes_note: String,
    preview: Vec<Vec<String>>,
    preview_note: String,
    pub(super) report: String,
    pub(super) pressed: Option<TemplatePressed>,
}

impl TemplateTab {
    pub(super) fn new(scope: ScopeFilterWidget) -> Self {
        let options = LeadersForOptions::default();
        Self {
            scope,
            scope_report: String::new(),
            taken_text: String::new(),
            ready: false,
            saved: vec![String::from(NEW_TEMPLATE)],
            saved_choice: Choice::at(0),
            name: String::new(),
            text: String::new(),
            format: Choice::at(0),
            live: true,
            spread: true,
            angle: spin_value(&FOR_ANGLE, options.angle * RAD_TO_DEG),
            length: spin_value(&FOR_LENGTH, options.length),
            every: 0.0,
            min_length: 0.0,
            repeat: 0.0,
            check: String::new(),
            check_error: false,
            attributes: Vec::new(),
            attributes_current: None,
            attributes_note: String::new(),
            preview: Vec::new(),
            preview_note: String::new(),
            report: String::new(),
            pressed: None,
        }
    }

    /// The saved template chosen: a label style's name, or None for a new template.
    fn saved_name(&self) -> Option<String> {
        match self.saved_choice.index {
            Some(at) if at > 0 => self.saved.get(at).cloned(),
            _ => None,
        }
    }

    /// The saved templates - the drawing's label styles - keeping the choice where it can.
    pub(super) fn fill_saved(&mut self, document: &Document) {
        let keep = self.saved_name();
        self.saved = vec![String::from(NEW_TEMPLATE)];
        self.saved.extend(document.model().label_styles.names());
        let at = keep
            .and_then(|name| self.saved.iter().position(|known| *known == name))
            .unwrap_or(0);
        self.saved_choice = Choice::at(at);
    }

    /// The saved template the leaders made would read live: asked for, and the editor still says
    /// what the saved one says.
    fn reads_saved(&self, document: &Document) -> Option<String> {
        let name = self.saved_name()?;
        let style = document.model().label_styles.find(&name)?;
        (self.live && style.text == self.text).then_some(name)
    }

    /// The note the leaders are made with: the saved template, read live, or the template typed.
    fn note(&self, document: &Document) -> Option<LeaderNote> {
        if let Some(name) = self.reads_saved(document) {
            return Some(LeaderNote {
                kind: LeaderNoteKind::LabelStyle,
                text: name,
            });
        }
        (!self.text.is_empty()).then(|| LeaderNote {
            kind: LeaderNoteKind::Template,
            text: self.text.clone(),
        })
    }

    fn options(&self, document: &Document) -> LeadersForOptions {
        LeadersForOptions {
            change: LeaderChange {
                note: self.note(document),
                ..LeaderChange::default()
            },
            angle: self.angle * DEG_TO_RAD,
            length: self.length,
            every: (self.every > 0.0).then_some(self.every),
            min_length: (self.min_length > 0.0).then_some(self.min_length),
            repeat: (self.repeat > 0.0).then_some(self.repeat),
            ..LeadersForOptions::default()
        }
    }

    /// What the scope takes, the attributes they carry, the check of the template and what each
    /// leader would say: worked out again whenever the template, the scope or the drawing changes.
    pub(super) fn update(&mut self, document: &Document) {
        self.attributes.clear();
        self.attributes_current = None;
        self.attributes_note.clear();
        self.preview.clear();
        self.preview_note.clear();
        self.check_error = false;
        self.check.clear();
        self.ready = false;
        let taken = match matched(document, &self.scope) {
            Ok(taken) => taken,
            Err(error) => {
                self.taken_text = String::from("Apply to cannot be read.");
                self.attributes_note = describe(&Err(error));
                return;
            }
        };
        self.taken_text = match taken.len() {
            0 if self.scope.choice() == ScopeChoice::Selection => String::from(
                "Nothing is selected: select the entities to label, or choose what to apply to.",
            ),
            0 => String::from("The scope takes no entity."),
            1 => String::from("1 entity taken"),
            count => format!("{count} entities taken"),
        };
        let context = leader_context(document);
        let found = data_values(document.model(), &taken, self.angle * DEG_TO_RAD, &context);
        self.attributes = found
            .rows
            .iter()
            .map(|row| {
                vec![
                    row.name.clone(),
                    format!("{} of {}", row.entities, found.offered),
                    row.example.clone(),
                ]
            })
            .collect();
        if found.read < found.taken {
            self.attributes_note =
                format!("Read from the first {} of {}.", found.read, found.taken);
        }
        if !self.text.is_empty()
            && let Err(error) = check_leader_template(&self.text)
        {
            self.check_error = true;
            self.check = describe(&Err(error));
            return;
        }
        if taken.is_empty() || self.note(document).is_none() {
            return;
        }
        let shown: Vec<EntityId> = taken.iter().copied().take(PREVIEW_READ).collect();
        match preview_leaders_for(
            document.model(),
            shown,
            &self.options(document),
            document.annotation_scale(),
            &context,
        ) {
            Ok(preview) => {
                self.preview = preview
                    .rows
                    .iter()
                    .map(|row| {
                        vec![
                            format!("{} {}", row.kind, row.target),
                            if row.skipped.is_empty() {
                                row.says.replace('\n', " / ")
                            } else {
                                format!("(none: {})", row.skipped)
                            },
                        ]
                    })
                    .collect();
                let of = if taken.len() > PREVIEW_READ {
                    format!(" (the first {PREVIEW_READ} of {})", taken.len())
                } else {
                    String::new()
                };
                self.preview_note = format!(
                    "{} would get a leader, {} would not{of}.",
                    preview.made, preview.skipped
                );
                self.ready = preview.made > 0;
            }
            Err(error) => {
                self.check_error = true;
                self.check = describe(&Err(error));
            }
        }
    }

    /// A value double-clicked: "{name}" at the end of the template, or the bare name inside an open
    /// calculated field.
    pub(super) fn insert_value(&mut self, document: &Document, name: &str) {
        if name.is_empty() {
            return;
        }
        insert_value_name(&mut self.text, name);
        self.update(document);
    }

    /// End field: the format chosen and the closing brace.
    fn end_field(&mut self) {
        let step = self
            .format
            .index
            .and_then(|at| FORMATS.get(at))
            .map_or("", |&(_, step)| step);
        if !step.is_empty() {
            self.text.push(':');
            self.text.push_str(step);
        }
        self.text.push('}');
    }

    /// The line Save runs: LABELSTYLE SET of a saved template of that name, else LABELSTYLE NEW of
    /// the first kind whose check takes the template. Refused, naming why, for no name, no
    /// template, or a template no label style can hold.
    pub(super) fn save_line(&self, document: &Document) -> Result<String> {
        let name = self.name.trim();
        if name.is_empty() {
            return Err(Error::new(
                ErrorCode::InvalidArgument,
                "name the template to save it",
            ));
        }
        if self.text.is_empty() {
            return Err(Error::new(
                ErrorCode::InvalidArgument,
                "the template is empty: build one to save",
            ));
        }
        let text = note_word("template", &self.text)?;
        let named = plain_word("template's name", name)?;
        if document.model().label_styles.find(name).is_some() {
            return Ok(format!("LABELSTYLE SET {named} text={text}"));
        }
        let mut first_why: Option<Error> = None;
        for kind in SAVE_KINDS {
            match check_label_template(&self.text, kind) {
                Ok(()) => {
                    return Ok(format!(
                        "LABELSTYLE NEW {named} kind={} text={text}",
                        to_string(kind)
                    ));
                }
                Err(error) => {
                    if first_why.is_none() {
                        first_why = Some(error);
                    }
                }
            }
        }
        let why = first_why
            .map(|error| describe(&Err(error)))
            .unwrap_or_default();
        Err(Error::new(
            ErrorCode::InvalidArgument,
            format!(
                "no label style can keep this template ({why}); Make Leaders still makes leaders \
                 with it"
            ),
        ))
    }

    /// The line Delete runs: LABELSTYLE DELETE of the saved template chosen.
    pub(super) fn delete_line(&self) -> Result<String> {
        let Some(name) = self.saved_name() else {
            return Err(Error::new(
                ErrorCode::InvalidArgument,
                "choose a saved template to delete",
            ));
        };
        Ok(format!(
            "LABELSTYLE DELETE {}",
            plain_word("template's name", &name)?
        ))
    }

    /// The line Make Leaders runs: LEADER FOR with the note, the direction and distance, `spread`
    /// when Keep the notes apart is ticked, and the scope's words.
    pub(super) fn make_line(&self, document: &Document, spread: NoteSpread) -> Result<String> {
        let scope = self.scope.verb_words()?;
        let Some(note) = self.note(document) else {
            return Err(Error::new(
                ErrorCode::InvalidArgument,
                "the template is empty: build one, or choose a saved one",
            ));
        };
        let change = LeaderChange {
            note: Some(note),
            ..LeaderChange::default()
        };
        leaders_for_line_along(
            &scope,
            &change,
            self.angle,
            self.length,
            LeaderAlong {
                every: self.every,
                min_length: self.min_length,
                repeat: self.repeat,
            },
            self.spread.then_some(spread),
        )
    }

    /// After a save: the saved template chosen is the one just written.
    pub(super) fn choose_saved(&mut self, document: &Document, name: &str) {
        self.fill_saved(document);
        if let Some(at) = self.saved.iter().position(|known| known == name) {
            self.saved_choice = Choice::at(at);
        }
    }

    pub(super) fn ui(&mut self, ui: &mut Ui, document: &Document) {
        let mut changed = false;
        let mut chosen_saved = false;
        let mut double_clicked: Option<String> = None;
        let live_enabled = self.saved_name().is_some_and(|name| {
            document
                .model()
                .label_styles
                .find(&name)
                .is_some_and(|style| style.text == self.text)
        });
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                let gap = ui.spacing().item_spacing.x;
                ui.set_width(BODY_WIDTH - WIDGET_WIDTH - gap);
                controls::label_as(
                    ui,
                    "leaderTemplateTaken",
                    &self.taken_text,
                    egui::Label::new(
                        RichText::new(self.taken_text.as_str())
                            .color(palette::text_muted().to_egui()),
                    )
                    .wrap(),
                );
                dialog::form(ui, |form| {
                    form.row("Saved template", |ui| {
                        let width = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
                        dialog::fixed_fields(ui, width);
                        chosen_saved = controls::choice(
                            ui,
                            "leaderTemplateSaved",
                            &self.saved,
                            &mut self.saved_choice,
                        )
                        .on_hover_text(
                            "The drawing's label styles: a saved template, which leaders made \
                             from it keep reading",
                        )
                        .changed();
                        ui.add_enabled_ui(self.saved_name().is_some(), |ui| {
                            if button(ui, "leaderTemplateDelete", "Delete")
                                .on_hover_text(
                                    "Delete the saved template (LABELSTYLE DELETE); refused while \
                                     a leader or a label reads it",
                                )
                                .clicked()
                            {
                                self.pressed = Some(TemplatePressed::Delete);
                            }
                        });
                    });
                    form.row("Save as", |ui| {
                        let width = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
                        dialog::fixed_fields(ui, width);
                        controls::text_with(
                            ui,
                            "leaderTemplateName",
                            &mut self.name,
                            TextOptions::default(),
                        );
                        if button(ui, "leaderTemplateSave", "Save")
                            .on_hover_text(
                                "Keep the template by this name, saved with the drawing \
                                 (LABELSTYLE NEW, or SET for one already saved)",
                            )
                            .clicked()
                        {
                            self.pressed = Some(TemplatePressed::Save);
                        }
                    });
                    form.row("Template", |ui| {
                        changed |= controls::text_with(
                            ui,
                            "leaderTemplateText",
                            &mut self.text,
                            TextOptions {
                                rows: 4,
                                ..TextOptions::default()
                            },
                        )
                        .on_hover_text(
                            "{prop.size} reads an attribute; {=prop.invert - prop.depth:.3f} \
                             works one out; & joins as text; if(test, then, else) picks and \
                             first(a, b) falls back when a is not there. Double-click an \
                             attribute below to put it in.",
                        )
                        .changed();
                    });
                    form.under(|ui| {
                        ui.horizontal_wrapped(|ui| {
                            for (name, text, tip, piece) in PIECES {
                                if button(ui, name, text).on_hover_text(tip).clicked() {
                                    self.text.push_str(piece);
                                    changed = true;
                                }
                            }
                        });
                    });
                    form.row("End field", |ui| {
                        let width = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
                        dialog::fixed_fields(ui, width);
                        let texts: Vec<String> = FORMATS
                            .iter()
                            .map(|&(text, _)| String::from(text))
                            .collect();
                        controls::choice(ui, "leaderTemplateFormat", &texts, &mut self.format);
                        if button(ui, "leaderTemplateEnd", "End field }")
                            .on_hover_text("Close the field with the format chosen")
                            .clicked()
                        {
                            self.end_field();
                            changed = true;
                        }
                    });
                    let check = self.check.clone();
                    let colour = if self.check_error {
                        palette::error().to_egui()
                    } else {
                        palette::text().to_egui()
                    };
                    if check.is_empty() {
                        layout::quiet_label(form.ui(), "leaderTemplateTextCheck", "", colour);
                    } else {
                        form.under(|ui| {
                            layout::quiet_label(ui, "leaderTemplateTextCheck", &check, colour);
                        });
                    }
                    form.row("Attributes", |ui| {
                        let shown = table_look(
                            ui,
                            "leaderTemplateAttributes",
                            &["Name", "Entities", "Example"],
                            &self.attributes,
                            self.attributes_current,
                            &[],
                            None,
                            TableLook {
                                fill: true,
                                empty: "No values: choose entities that offer some",
                            },
                        );
                        if let Some(at) = shown.chosen {
                            self.attributes_current = Some(at);
                        }
                        if let Some(at) = shown.double_clicked {
                            double_clicked = self.attributes.get(at).map(|row| row[0].clone());
                        }
                    });
                    let attributes_note = self.attributes_note.clone();
                    form.under(|ui| {
                        layout::quiet_label(
                            ui,
                            "leaderTemplateAttributesNote",
                            &attributes_note,
                            palette::text_muted().to_egui(),
                        );
                    });
                    form.row("Preview", |ui| {
                        table_look(
                            ui,
                            "leaderTemplatePreview",
                            &["Entity", "Says"],
                            &self.preview,
                            None,
                            &[],
                            None,
                            TableLook {
                                fill: true,
                                empty: "Nothing to preview: build a template and choose entities",
                            },
                        );
                    });
                    let preview_note = self.preview_note.clone();
                    form.under(|ui| {
                        layout::quiet_label(
                            ui,
                            "leaderTemplatePreviewNote",
                            &preview_note,
                            palette::text().to_egui(),
                        );
                    });
                });
                dialog::section(ui, "Leaders");
                dialog::form(ui, |form| {
                    form.under(|ui| {
                        ui.add_enabled_ui(live_enabled, |ui| {
                            changed |= check(
                                ui,
                                "leaderTemplateLive",
                                "Leaders keep reading the saved template (a later Save updates \
                                 them)",
                                &mut self.live,
                            )
                            .changed();
                        });
                    });
                    form.under(|ui| {
                        check(
                            ui,
                            "leaderTemplateSpread",
                            "Keep the notes apart (each moved clear of the others; tips stay)",
                            &mut self.spread,
                        );
                    });
                    form.row("Note direction", |ui| {
                        changed |=
                            controls::spin(ui, "leaderTemplateAngle", &mut self.angle, FOR_ANGLE)
                                .changed();
                    });
                    form.row("Note distance on paper", |ui| {
                        changed |= controls::spin(
                            ui,
                            "leaderTemplateLength",
                            &mut self.length,
                            FOR_LENGTH,
                        )
                        .changed();
                    });
                    form.row("A leader every (0: one per line)", |ui| {
                        changed |=
                            controls::spin(ui, "leaderTemplateEvery", &mut self.every, ALONG_METRES)
                                .changed();
                    });
                    form.row("Skip lines shorter than", |ui| {
                        changed |= controls::spin(
                            ui,
                            "leaderTemplateMinLength",
                            &mut self.min_length,
                            ALONG_METRES,
                        )
                        .changed();
                    });
                    form.row("Skip a note repeated within", |ui| {
                        changed |= controls::spin(
                            ui,
                            "leaderTemplateRepeat",
                            &mut self.repeat,
                            ALONG_METRES,
                        )
                        .changed();
                    });
                });
                layout::quiet_label(
                    ui,
                    "leaderTemplateReport",
                    &self.report,
                    palette::text().to_egui(),
                );
            });
            ui.vertical(|ui| {
                if self.scope.ui(ui) {
                    changed = true;
                }
                layout::quiet_label(
                    ui,
                    "leaderTemplateScopeReport",
                    &self.scope_report,
                    palette::text().to_egui(),
                );
            });
        });
        if chosen_saved {
            if let Some(name) = self.saved_name()
                && let Some(style) = document.model().label_styles.find(&name)
            {
                self.text.clone_from(&style.text);
                self.name.clone_from(&name);
            }
            changed = true;
        }
        if let Some(name) = double_clicked {
            insert_value_name(&mut self.text, &name);
            changed = true;
        }
        if changed {
            self.update(document);
            ui.ctx().request_repaint();
        }
    }
}
