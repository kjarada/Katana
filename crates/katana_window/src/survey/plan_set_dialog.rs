//! Survey > Make Utility Plan Set...: UTILITY PLANSET in the window (docs/subsurface_utilities.md,
//! "A plan set in one step"). The dialog does no work of its own: it builds the verb line from its
//! fields (plan_set_line) and hands it to the window's one executor, which runs the plan set's
//! lines as a script - each logged and undoable as if typed. Preview runs the same line with
//! PREVIEW and shows the lines it would run.

use egui::Ui;
use katana_core::text::format_exact_real;
use katana_core::Result;

use katana_cad::annotation::command_words::command_word;

use crate::drive::{Choice, SpinRange, button, choice, line, spin};
use crate::host::Host;
use crate::shell::DialogFrame;
use crate::shell::dialog;

/// The dialog's object name: how --dialog and the drive harness find it.
pub const PLAN_SET_DIALOG: &str = "utilityPlanSetDialog";

/// The photograph's providers the dialog offers, by ONLINE's provider id: none, or the NSW
/// imagery (docs/geoprocessing.md, the Online Data catalogue).
const IMAGERY: [(&str, &str); 2] = [("", "None"), ("nsw-spatial", "NSW Spatial Services imagery")];

const SCALE: SpinRange = SpinRange::new(50.0, 20_000.0, 50.0, 0);
const OPACITY: SpinRange = SpinRange::new(0.0, 1.0, 0.05, 2);
const METRES: SpinRange = SpinRange::new(0.0, 1000.0, 1.0, 1).with_suffix(" m");

/// What the dialog's fields say: the line plan_set_line writes.
#[derive(Clone, Debug, PartialEq)]
pub struct PlanSetForm {
    pub services: String,
    pub drainage: String,
    pub alignment: String,
    pub scale: f64,
    /// ONLINE's provider id; empty: no photograph.
    pub imagery: String,
    pub fade: f64,
    pub extent: f64,
    /// 0: the verb's default at the scale.
    pub every: f64,
    pub min_length: f64,
    /// TITLEBLOCK field and value; an empty value is left out.
    pub titles: Vec<(String, String)>,
}

impl Default for PlanSetForm {
    fn default() -> Self {
        Self {
            services: String::from("utilities"),
            drainage: String::from("drainage"),
            alignment: String::new(),
            scale: 500.0,
            imagery: String::new(),
            fade: 0.45,
            extent: 2.0,
            every: 0.0,
            min_length: 0.0,
            titles: TITLE_FIELDS
                .iter()
                .map(|(field, _)| (String::from(*field), String::new()))
                .collect(),
        }
    }
}

/// The title block's lines the dialog fills, by TITLEBLOCK's field names, and what the NSW frame
/// prints each as.
const TITLE_FIELDS: [(&str, &str); 5] = [
    ("project1", "LGA"),
    ("project2", "Address"),
    ("project3", "Address details"),
    ("project4", "Purpose"),
    ("setnumber", "Drawing set number"),
];

/// The UTILITY PLANSET line the form asks for, with PREVIEW when `preview`. Each value one word
/// of the line (command_word): refused for a value a line cannot say (a double quote).
pub fn plan_set_line(form: &PlanSetForm, preview: bool) -> Result<String> {
    let mut words = vec![
        String::from("UTILITY PLANSET"),
        format!("services={}", command_word(form.services.trim())?),
        format!("drainage={}", command_word(form.drainage.trim())?),
        format!("scale={}", format_exact_real(form.scale)),
    ];
    if !form.alignment.trim().is_empty() {
        words.push(format!("alignment={}", command_word(form.alignment.trim())?));
    }
    words.push(if form.imagery.is_empty() {
        String::from("imagery=off")
    } else {
        format!("imagery={}", command_word(&form.imagery)?)
    });
    words.push(format!("fade={}", format_exact_real(form.fade)));
    words.push(format!("extent={}", format_exact_real(form.extent)));
    if form.every > 0.0 {
        words.push(format!("every={}", format_exact_real(form.every)));
    }
    if form.min_length > 0.0 {
        words.push(format!("minlength={}", format_exact_real(form.min_length)));
    }
    for (field, value) in &form.titles {
        if !value.trim().is_empty() {
            words.push(format!("title.{field}={}", command_word(value.trim())?));
        }
    }
    if preview {
        words.push(String::from("PREVIEW"));
    }
    Ok(words.join(" "))
}

/// The dialog (see the module comment).
pub struct PlanSetDialog {
    frame: DialogFrame,
    visible: bool,
    pub form: PlanSetForm,
    imagery: Choice,
    reply: String,
    status: String,
    status_error: bool,
}

impl Default for PlanSetDialog {
    fn default() -> Self {
        Self::new()
    }
}

impl PlanSetDialog {
    pub fn new() -> Self {
        Self {
            frame: DialogFrame::new(PLAN_SET_DIALOG, "Make Utility Plan Set"),
            visible: false,
            form: PlanSetForm::default(),
            imagery: Choice::at(0),
            reply: String::new(),
            status: String::new(),
            status_error: false,
        }
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    /// Shown; with the NSW customisation in use the NSW photograph is offered first, as that
    /// customisation's plans have it.
    pub fn show(&mut self, host: &dyn Host) {
        if !self.visible && host.document().customisation_state().name == "NSW" {
            self.imagery = Choice::at(1);
            self.form.imagery = String::from(IMAGERY[1].0);
        }
        self.visible = true;
    }

    pub fn hide(&mut self) {
        self.visible = false;
    }

    pub fn ui(&mut self, ui: &mut Ui, host: &mut dyn Host) {
        if !self.visible {
            return;
        }
        let ctx = ui.ctx().clone();
        let mut frame = self.frame.clone();
        let mut lent: (&mut Self, &mut dyn Host) = (&mut *self, &mut *host);
        let shown = frame.show(
            &ctx,
            &mut lent,
            |ui, lent| lent.0.body(ui),
            |ui, lent| lent.0.footer(ui, &mut *lent.1),
        );
        self.frame = frame;
        if shown.closed {
            self.hide();
        }
    }

    fn body(&mut self, ui: &mut Ui) {
        dialog::note(
            ui,
            "The drawn services and drainage made a plan set: a note on each run, the extent of \
             the investigation, the photograph, north-up plans of each series along the job, \
             their overviews and the title block. Each step runs as its own command.",
        );
        dialog::section(ui, "What is drawn");
        dialog::form(ui, |form| {
            form.row("Services layer", |ui| line(ui, "planSetServices", &mut self.form.services));
            form.row("Drainage layer (empty: none)", |ui| {
                line(ui, "planSetDrainage", &mut self.form.drainage)
            });
            form.row("Corridor (empty: through the services)", |ui| {
                line(ui, "planSetAlignment", &mut self.form.alignment)
            });
        });
        dialog::section(ui, "Plans");
        dialog::form(ui, |form| {
            form.row("Scale (1 : n)", |ui| spin(ui, "planSetScale", &mut self.form.scale, SCALE));
            form.row("A note every (0: by the scale)", |ui| {
                spin(ui, "planSetEvery", &mut self.form.every, METRES)
            });
            form.row("No note on runs shorter than (0: by the scale)", |ui| {
                spin(ui, "planSetMinLength", &mut self.form.min_length, METRES)
            });
            form.row("Extent outline each side (0: none)", |ui| {
                spin(ui, "planSetExtent", &mut self.form.extent, METRES)
            });
            form.row("Photograph", |ui| {
                let items: Vec<String> =
                    IMAGERY.iter().map(|(_, text)| String::from(*text)).collect();
                let response = choice(ui, "planSetImagery", &items, &mut self.imagery);
                if let Some(at) = self.imagery.index {
                    self.form.imagery = String::from(IMAGERY[at.min(IMAGERY.len() - 1)].0);
                }
                response
            });
            form.row("Photograph opacity", |ui| {
                spin(ui, "planSetFade", &mut self.form.fade, OPACITY)
            });
        });
        dialog::section(ui, "Title block");
        dialog::form(ui, |form| {
            for (at, (field, label)) in TITLE_FIELDS.iter().enumerate() {
                let name = format!("planSetTitle_{field}");
                form.row(label, |ui| line(ui, &name, &mut self.form.titles[at].1));
            }
        });
        dialog::reply(ui, "planSetReply", &mut self.reply, dialog::REPLY_ROWS);
    }

    fn footer(&mut self, ui: &mut Ui, host: &mut dyn Host) {
        let status = self.status.clone();
        let is_error = self.status_error;
        let ((), (close, preview, make)) = dialog::button_row(
            ui,
            |ui| {
                dialog::status(ui, "planSetStatus", &status, is_error);
            },
            |ui| {
                let close = button(ui, "planSetClose", "Close").clicked();
                let preview = button(ui, "planSetPreview", "Preview").clicked();
                let make = crate::drive::primary(ui, "planSetMake", "Make Plan Set").clicked();
                (close, preview, make)
            },
        );
        if preview {
            self.run(host, true);
        }
        if make {
            self.run(host, false);
        }
        if close {
            self.hide();
        }
    }

    /// The line through the window's one executor: the reply shown, the status what it came to.
    fn run(&mut self, host: &mut dyn Host, preview: bool) {
        match plan_set_line(&self.form, preview) {
            Err(error) => {
                self.status = error.describe();
                self.status_error = true;
            }
            Ok(line) => {
                let outcome = host.run(&line);
                self.reply = if outcome.error.is_empty() {
                    outcome.reply.clone()
                } else {
                    format!("{}\n{}", outcome.reply, outcome.error)
                };
                self.status_error = !outcome.ok;
                self.status = String::from(match (preview, outcome.ok) {
                    (true, true) => "The lines the plan set would run.",
                    (false, true) => "Plan set made: File > Sheets shows it, Plot plots it.",
                    (_, false) => "Refused: the reply says why.",
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{PlanSetForm, plan_set_line};

    // The fields left as they open: the defaults the verb would take, the photograph off, the
    // scale's defaults left to the verb (no every=, no minlength=), no title line.
    #[test]
    fn the_form_as_it_opens_writes_the_verbs_own_defaults() {
        let line = plan_set_line(&PlanSetForm::default(), false).expect("a line");
        assert_eq!(
            line,
            "UTILITY PLANSET services=utilities drainage=drainage scale=500 imagery=off fade=0.45 \
             extent=2"
        );
    }

    // What a person fills in reaches the line, each value one word; Preview adds PREVIEW.
    #[test]
    fn filled_fields_are_written_as_words_of_the_line_and_preview_says_so() {
        let mut form = PlanSetForm {
            alignment: String::from("MC 01"),
            imagery: String::from("nsw-spatial"),
            every: 60.0,
            min_length: 4.0,
            ..PlanSetForm::default()
        };
        form.titles[0].1 = String::from("The Hills Shire");
        form.titles[4].1 = String::from("DS-2026-169");
        let line = plan_set_line(&form, true).expect("a line");
        assert_eq!(
            line,
            "UTILITY PLANSET services=utilities drainage=drainage scale=500 alignment=\"MC 01\" \
             imagery=nsw-spatial fade=0.45 extent=2 every=60 minlength=4 \
             title.project1=\"The Hills Shire\" title.setnumber=DS-2026-169 PREVIEW"
        );
        // A value a line cannot say is refused, not cut short.
        form.titles[1].1 = String::from("12 \"A\" St");
        assert!(plan_set_line(&form, false).is_err());
    }
}