//! The survey job verbs: a job's observations by id, one left out or put back,
//! the job re-adjusted, and what the reduction makes of its observations -
//! the Survey Jobs dialog's Observations and Residuals, on a line, so that
//! katana_cli, katana_mcp and the window's command line give one reply
//! (docs/survey.md, "Leaving out an observation"). Here, in the app layer,
//! beside SURVEY IMPORT, because a job is re-read through surveyio's reader,
//! which cad may not see (tools/check_layering.cmake).
//!
//! ```text
//! SURVEY JOBS
//! SURVEY OBSERVATIONS <job> [SETUP <name>] [TARGET <point>]
//! SURVEY EXCLUDE <job> <id> ... [HANDEDITS keep|overwrite|refuse]
//! SURVEY INCLUDE <job> <id> ... [HANDEDITS keep|overwrite|refuse]
//! SURVEY READJUST <job> [SET <key>=<value> ...] [HANDEDITS keep|overwrite|refuse]
//! SURVEY RESIDUALS <job> [WORST <n>]
//! ```
//!
//! An observation's id is `<setup>.<number>` (katana_survey's
//! observation_ids). EXCLUDE and INCLUDE change the job's
//! `observations.exclude` setting and re-adjust the job with it, READJUST with
//! the SET items SURVEY IMPORT takes, each ONE undo step through cad's
//! ReadjustSurveyJobCommand - the command the dialog's Apply runs. JOBS,
//! OBSERVATIONS and RESIDUALS change nothing: they read the job's stored bytes
//! again and reduce them with its settings, as the dialog's Preview does, so
//! what they say is what the job's settings give against the drawing as it is
//! now.
//!
//! Every reduction here runs at once, on the caller's thread: a line has no
//! busy bar to show, and the window runs it on its interface thread as it runs
//! every line (docs/survey.md, "Not done").

use std::cmp::Ordering;
use std::collections::BTreeSet;

use katana_cad::linework_verbs::survey_import_finish;
use katana_cad::survey_job::{
    HandEditPolicy, ReadjustSurveyJobCommand, SurveyJobChanges, SurveyJobReadjustment,
    SurveyJobReader, default_reduction, hand_edits_of, reduce_for_drawing, reduction_context_for,
};
use katana_cad::{Document, SurveyJob};
use katana_core::civil_date::now_utc;
use katana_core::text::equals_ignoring_case;
use katana_core::{Error, ErrorCode, Result, Status};
use katana_survey::data_model::{Face, Observation, observation_kind_name, observation_source};
use katana_survey::observation_ids::{
    NamedObservation, ObservationId, find_observation, measured_values, named_observations,
    observation_ends, observation_face, report_rows,
};
use katana_survey::reduction::{ComputedPoint, ReductionOutcome};
use katana_survey::reduction_report::{AdjustmentReport, ReductionReport, ReportObservation};
use katana_survey::reduction_settings::serialise_reduction_settings;
use katana_survey::report_summary::method_text;
use katana_survey::{AdjustmentMethod, ReductionSettings, SurveyProject};
use katana_surveyio::{
    ReadOptions, ReadResult, SiblingFile, format_registry, read_survey, report_input_for,
    siblings_in_memory,
};

use crate::import_records::{record_number, record_text};
use crate::survey_verbs::{adjustment_record, reduction_records, settings_with_items};

const USAGE: &str = "SURVEY JOBS | SURVEY OBSERVATIONS <job> [SETUP <name>] [TARGET <point>] | \
                     SURVEY EXCLUDE|INCLUDE <job> <id> ... [HANDEDITS keep|overwrite|refuse] | \
                     SURVEY READJUST <job> [SET <key>=<value> ...] \
                     [HANDEDITS keep|overwrite|refuse] | SURVEY RESIDUALS <job> [WORST <n>]";

// The reduction's warnings a reply lists; the rest are counted. As SURVEY
// IMPORT lists them (survey_verbs).
const LISTED_WARNINGS: usize = 20;

// The points a re-adjustment's reply names, each a record; the rest are
// counted. A re-adjustment that moves every point of a large job would
// otherwise reply with thousands of lines nobody reads; the counts are whole.
const LISTED_POINTS: usize = 100;

const HANDEDITS: &str = "HANDEDITS";

fn same_word(a: &str, b: &str) -> bool {
    equals_ignoring_case(a.as_bytes(), b.as_bytes())
}

fn refused(why: String) -> Error {
    Error::new(ErrorCode::InvalidArgument, format!("{why}; usage: {USAGE}"))
}

// "A", "A and B", "A, B and C".
fn listed(items: &[String]) -> String {
    let mut text = String::new();
    for (i, item) in items.iter().enumerate() {
        if i != 0 {
            text.push_str(if i + 1 == items.len() { " and " } else { ", " });
        }
        text.push_str(item);
    }
    text
}

fn not_an_id(word: &str) -> Error {
    refused(format!(
        "'{word}' is not an observation id: an id is <setup>.<number>, such as 2.7, as SURVEY \
         OBSERVATIONS lists them"
    ))
}

// ---- the job and its stored bytes --------------------------------------------------

/// A job's stored bytes read again with the reader its format names, its
/// sibling files served from memory: the folder they came from is neither
/// needed nor looked at. The one reading of a job's bytes, which the window's
/// Survey Jobs dialog reads through too (stored_job_reader).
pub fn read_stored_job(job: &SurveyJob) -> Result<ReadResult> {
    let files: Vec<SiblingFile> = job
        .sibling_files
        .iter()
        .map(|file| SiblingFile {
            name: file.name.clone(),
            bytes: file.bytes.clone(),
        })
        .collect();
    let options = ReadOptions {
        siblings: Some(siblings_in_memory(files)),
        ..ReadOptions::default()
    };
    read_survey(
        format_registry(),
        &job.format_id,
        &job.source_bytes,
        &job.source_file_name,
        &options,
    )
}

/// read_stored_job as the SurveyJobReader cad's ReadjustSurveyJobCommand is
/// handed.
pub fn stored_job_reader() -> SurveyJobReader {
    Box::new(|job: &SurveyJob| -> Result<SurveyProject> {
        read_stored_job(job).map(|read| read.project)
    })
}

/// The job of `id`, or NotFound naming the jobs the drawing has.
pub fn job_of<'a>(document: &'a Document, id: &str) -> Result<&'a SurveyJob> {
    document.find_survey_job(id).ok_or_else(|| {
        let ids: Vec<String> = document
            .survey_jobs()
            .iter()
            .map(|job| job.id.clone())
            .collect();
        Error::new(
            ErrorCode::NotFound,
            if ids.is_empty() {
                format!("this drawing has no survey job {id}: it has none")
            } else {
                format!(
                    "this drawing has no survey job {id}; its jobs are {}",
                    listed(&ids)
                )
            },
        )
    })
}

// What the job last placed, as a re-adjustment takes it for the report's
// shifts (cad's ReadjustSurveyJobCommand).
fn previous_of(job: &SurveyJob) -> Vec<ComputedPoint> {
    job.placed_points
        .iter()
        .map(|placed| ComputedPoint {
            id: placed.point_id.clone(),
            northing: placed.northing,
            easting: placed.easting,
            elevation: placed.elevation,
            ..ComputedPoint::default()
        })
        .collect()
}

// The job read again and reduced with its own settings against the drawing as
// it is now - the dialog's Preview, changing nothing. The report's time is
// left empty: nothing read here shows it, and an empty one keeps two runs
// alike.
struct JobRun {
    read: ReadResult,
    outcome: ReductionOutcome,
}

fn reduce_job(document: &Document, job: &SurveyJob) -> Result<JobRun> {
    let read = read_stored_job(job)?;
    let mut context = reduction_context_for(document)?;
    context.input = report_input_for(&read, &job.source_file_name);
    context.previous = previous_of(job);
    let outcome = reduce_for_drawing(
        &read.project,
        &job.settings,
        &context.to_reduction_context(),
    )?;
    Ok(JobRun { read, outcome })
}

/// Refuses settings that leave out an observation `project` does not have,
/// naming each: SURVEY IMPORT's SET observations.exclude and SURVEY
/// READJUST's, checked against the file before anything is drawn. (A stored
/// job whose file reads otherwise with a later reader is the reduction's to
/// warn of.)
pub fn check_excluded_ids(project: &SurveyProject, settings: &ReductionSettings) -> Status {
    let missing: Vec<String> = settings
        .excluded_observations
        .iter()
        .filter(|id| find_observation(project, **id).is_none())
        .map(|id| format!("{id}"))
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    Err(Error::new(
        ErrorCode::NotFound,
        format!(
            "the file has no observation {}: it has {} setup(s) and {} observation(s), which \
             SURVEY OBSERVATIONS lists by id",
            listed(&missing),
            project.stations.len(),
            named_observations(project).len()
        ),
    ))
}

fn face_word(face: Face) -> &'static str {
    match face {
        Face::Left => "left",
        Face::Right => "right",
        Face::Unknown => "unknown",
    }
}

/// The records saying which observations `ids` leave out of `project`, each
/// after a line break, `word` the record's name: "excluded" in SURVEY IMPORT's
/// reply and EXCLUDE's, "included" in INCLUDE's.
pub fn observation_records(project: &SurveyProject, ids: &[ObservationId], word: &str) -> String {
    let mut records = String::new();
    for &id in ids {
        let Some(named) = find_observation(project, id) else {
            continue;
        };
        let (_, target) = observation_ends(named.observation);
        records.push_str(&format!(
            "\n{word} id={id} setup={} target={} kind={} face={} record={}",
            record_text(named.station.map_or("", |station| station.setup.id.as_str())),
            record_text(target),
            record_text(&observation_kind_name(named.observation)),
            face_word(observation_face(named.observation)),
            observation_source(named.observation).record_number
        ));
    }
    records
}

// ---- SURVEY JOBS -------------------------------------------------------------------

/// One job as SURVEY JOBS and katana_survey_job list it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct JobSummary {
    pub id: String,
    pub file: String,
    pub format: String,
    /// None where the stored bytes cannot be read with this build's reader:
    /// `unreadable` says why.
    pub setups: Option<usize>,
    pub observations: Option<usize>,
    pub points: usize,
    pub excluded: usize,
    pub method: String,
    pub layer: String,
    pub unreadable: String,
}

/// Every job of the drawing, in its order, its file read again for the counts.
pub fn survey_jobs(document: &Document) -> Vec<JobSummary> {
    document
        .survey_jobs()
        .iter()
        .map(|job| {
            let mut summary = JobSummary {
                id: job.id.clone(),
                file: job.source_file_name.clone(),
                format: job.format_id.clone(),
                points: job.placed_points.len(),
                excluded: job.settings.excluded_observations.len(),
                method: method_text(&job.settings),
                layer: job.layer.clone(),
                ..JobSummary::default()
            };
            match read_stored_job(job) {
                Ok(read) => {
                    summary.setups = Some(read.project.stations.len());
                    summary.observations = Some(named_observations(&read.project).len());
                }
                Err(error) => summary.unreadable = error.describe(),
            }
            summary
        })
        .collect()
}

fn optional_count(count: Option<usize>) -> String {
    count.map_or_else(|| String::from("none"), |count| format!("{count}"))
}

fn run_jobs(document: &Document, words: &[String]) -> Result<String> {
    if words.len() > 2 {
        return Err(refused(format!(
            "SURVEY JOBS takes nothing after it, and '{}' was given",
            words[2]
        )));
    }
    let jobs = survey_jobs(document);
    let mut reply = format!("jobs count={}", jobs.len());
    for job in &jobs {
        reply.push_str(&format!(
            "\njob id={} file={} format={} setups={} observations={} points={} excluded={} \
             method={} layer={}",
            record_text(&job.id),
            record_text(&job.file),
            record_text(&job.format),
            optional_count(job.setups),
            optional_count(job.observations),
            job.points,
            job.excluded,
            record_text(&job.method),
            record_text(&job.layer)
        ));
        if !job.unreadable.is_empty() {
            reply.push_str(&format!(" unreadable={}", record_text(&job.unreadable)));
        }
    }
    Ok(reply)
}

// ---- SURVEY OBSERVATIONS -----------------------------------------------------------

/// What became of an observation in the job's reduction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ObservationState {
    /// Reduced and used.
    #[default]
    Used,
    /// Thrown away by the reduction: outside the face tolerance with the
    /// pair excluded, an outlier rejected, a distance with no zenith ...
    Rejected,
    /// Left out by the person.
    Excluded,
    /// The report has no row for it.
    NotReduced,
}

impl ObservationState {
    pub fn word(self) -> &'static str {
        match self {
            Self::Used => "used",
            Self::Rejected => "rejected",
            Self::Excluded => "excluded",
            Self::NotReduced => "not-reduced",
        }
    }
}

/// An adjustment's residual of an observation.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ObservationResidual {
    /// v = adjusted - observed, in the observation's unit.
    pub residual: f64,
    /// A-priori.
    pub sigma: f64,
    pub standardised: Option<f64>,
    pub state: &'static str,
}

/// One observation of a job, as SURVEY OBSERVATIONS lists it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ObservationRow {
    pub id: ObservationId,
    /// The setup's name; empty for an observation of no setup.
    pub setup: String,
    pub at: String,
    pub target: String,
    pub kind: String,
    /// What it measured, in `unit` (katana_survey's measured_values).
    pub values: Vec<f64>,
    pub unit: &'static str,
    pub face: Face,
    pub pointing: usize,
    /// The record of the file it was read from; 0 when the reader gives none.
    pub record: usize,
    pub excluded: bool,
    pub state: ObservationState,
    /// Why the reduction rejected it; empty otherwise.
    pub reason: String,
    /// For one face of a face-left / face-right pair, the pair's spread in
    /// this observation's quantity: horizontal and zenith in radians, distance
    /// in metres.
    pub face_spread: Option<f64>,
    /// Its residual in an adjustment (or a resection), where one ran.
    pub residual: Option<ObservationResidual>,
}

/// A job's observations, as SURVEY OBSERVATIONS lists them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ObservationsListing {
    pub job_id: String,
    pub file: String,
    /// The file's setups, by name, in its order.
    pub setups: Vec<String>,
    /// Every observation of the file, whatever the filter took.
    pub observations: usize,
    /// How many of them the person left out.
    pub excluded: usize,
    pub method: String,
    /// Those the filter took, in id order.
    pub rows: Vec<ObservationRow>,
}

// The labels an adjustment gives the residuals of an observation of this kind
// (reduction_adjust.rs: "angle at S1: B -> P", "distance at S1: P", "height
// difference at S1: P", "direction at S1: P" in a resection, the kind's own
// name for one of no setup).
fn residual_labels(observation: &Observation) -> &'static [&'static str] {
    match observation {
        Observation::HorizontalDirection(_) | Observation::HorizontalAngle(_) => {
            &["angle ", "direction ", "horizontal angle ", "azimuth "]
        }
        Observation::Azimuth(_) => &["azimuth"],
        Observation::Distance(_) => &["distance ", "horizontal distance ", "slope distance "],
        Observation::ZenithAngle(_) | Observation::VerticalAngle(_) => &["height difference "],
        Observation::LevelDifference(_) => &["level difference "],
        _ => &["GNSS "],
    }
}

// The residual an adjustment or a resection gives `observation`: the first
// whose record is the observation's and whose label is of its kind. A meaned
// face pair is one observation to an adjustment, carrying its face-left
// shot's record, so a face-right reading finds none (docs/survey.md, "Not
// done").
fn residual_of(report: &ReductionReport, observation: &Observation) -> Option<ObservationResidual> {
    let source = observation_source(observation);
    if source.record_number == 0 {
        return None;
    }
    let labels = residual_labels(observation);
    let resections = report
        .resections
        .iter()
        .flat_map(|resection| std::iter::once(&resection.horizontal).chain(&resection.height));
    for adjustment in report.adjustments.iter().chain(resections) {
        for residual in &adjustment.residuals {
            if residual.source == *source
                && labels
                    .iter()
                    .any(|label| residual.observation.starts_with(label))
            {
                return Some(ObservationResidual {
                    residual: residual.residual,
                    sigma: residual.sigma,
                    standardised: residual.standardised,
                    state: residual_state(residual.flagged, residual.rejected),
                });
            }
        }
    }
    None
}

fn residual_state(flagged: bool, rejected: bool) -> &'static str {
    if rejected {
        "rejected"
    } else if flagged {
        "flagged"
    } else {
        "used"
    }
}

// The face pair's spread in this observation's quantity, where it is one face
// of a pair the reduction checked.
fn face_spread_of(
    report: &ReductionReport,
    setup: &str,
    target: &str,
    observation: &Observation,
) -> Option<f64> {
    let source = observation_source(observation);
    if source.record_number == 0 {
        return None;
    }
    let pair = report.face_pairs.iter().find(|pair| {
        pair.station_id == setup
            && pair.target_id == target
            && (pair.left == *source || pair.right == *source)
    })?;
    match observation {
        Observation::HorizontalDirection(_) => pair.horizontal_spread,
        Observation::ZenithAngle(_) | Observation::VerticalAngle(_) => pair.zenith_spread,
        Observation::Distance(_) => pair.distance_spread,
        _ => None,
    }
}

fn observation_row(
    named: &NamedObservation<'_>,
    row: Option<&ReportObservation>,
    report: &ReductionReport,
    excluded: bool,
) -> ObservationRow {
    let observation = named.observation;
    let (at, target) = observation_ends(observation);
    let measured = measured_values(observation);
    let setup = named
        .station
        .map(|station| station.setup.id.clone())
        .unwrap_or_default();
    let (state, reason) = match row {
        Some(row) if row.excluded => (ObservationState::Excluded, String::new()),
        Some(row) if row.rejected => (ObservationState::Rejected, row.rejection_reason.clone()),
        Some(_) => (ObservationState::Used, String::new()),
        None if excluded => (ObservationState::Excluded, String::new()),
        None => (ObservationState::NotReduced, String::new()),
    };
    ObservationRow {
        id: named.id,
        face_spread: face_spread_of(report, &setup, target, observation),
        residual: residual_of(report, observation),
        setup,
        at: String::from(at),
        target: String::from(target),
        kind: observation_kind_name(observation),
        values: measured.values,
        unit: measured.unit,
        face: observation_face(observation),
        pointing: katana_survey::data_model::observation_pointing(observation)
            .map_or(0, |pointing| pointing.index),
        record: observation_source(observation).record_number,
        excluded,
        state,
        reason,
    }
}

/// A job's observations by id, each with what its reduction made of it - the
/// job's stored bytes read again and reduced with its settings, as Preview
/// does - those of `setup` and taken to `target` when given. NotFound for a
/// job the drawing does not have, or a setup the job does not; a target
/// nothing is taken to lists none.
pub fn job_observations(
    document: &Document,
    job_id: &str,
    setup: Option<&str>,
    target: Option<&str>,
) -> Result<ObservationsListing> {
    let job = job_of(document, job_id)?;
    let run = reduce_job(document, job)?;
    let project = &run.read.project;
    let setups: Vec<String> = project
        .stations
        .iter()
        .map(|station| station.setup.id.clone())
        .collect();
    if let Some(wanted) = setup
        && !setups.iter().any(|name| name == wanted)
    {
        return Err(Error::new(
            ErrorCode::NotFound,
            format!(
                "survey job {} has no setup {wanted}; its setups are {}",
                job.id,
                if setups.is_empty() {
                    String::from("none")
                } else {
                    listed(&setups)
                }
            ),
        ));
    }
    let named = named_observations(project);
    let rows = report_rows(&run.outcome.report, &named);
    let excluded: BTreeSet<ObservationId> =
        job.settings.excluded_observations.iter().copied().collect();
    let mut listing = ObservationsListing {
        job_id: job.id.clone(),
        file: job.source_file_name.clone(),
        setups,
        observations: named.len(),
        excluded: named
            .iter()
            .filter(|each| excluded.contains(&each.id))
            .count(),
        method: method_text(&job.settings),
        rows: Vec::new(),
    };
    for (each, row) in named.iter().zip(&rows) {
        let setup_name = each.station.map_or("", |station| station.setup.id.as_str());
        let (_, to) = observation_ends(each.observation);
        if setup.is_some_and(|wanted| wanted != setup_name)
            || target.is_some_and(|wanted| wanted != to)
        {
            continue;
        }
        let row = row.map(|at| &run.outcome.report.observations[at]);
        listing.rows.push(observation_row(
            each,
            row,
            &run.outcome.report,
            excluded.contains(&each.id),
        ));
    }
    Ok(listing)
}

fn values_text(values: &[f64]) -> String {
    let texts: Vec<String> = values.iter().map(|value| record_number(*value)).collect();
    texts.join(",")
}

fn optional_number(value: Option<f64>) -> String {
    value.map_or_else(|| String::from("none"), record_number)
}

fn observation_record(row: &ObservationRow) -> String {
    let mut record = format!(
        "\nobservation id={} setup={} at={} target={} kind={} value={} unit={} face={} \
         pointing={} record={} excluded={} state={}",
        row.id,
        record_text(&row.setup),
        record_text(&row.at),
        record_text(&row.target),
        record_text(&row.kind),
        values_text(&row.values),
        row.unit,
        face_word(row.face),
        row.pointing,
        row.record,
        if row.excluded { "yes" } else { "no" },
        row.state.word()
    );
    if !row.reason.is_empty() {
        record.push_str(&format!(" reason={}", record_text(&row.reason)));
    }
    if let Some(spread) = row.face_spread {
        record.push_str(&format!(" face_spread={}", record_number(spread)));
    }
    if let Some(residual) = &row.residual {
        record.push_str(&format!(
            " residual={} sigma={} standardised={} residual_state={}",
            record_number(residual.residual),
            record_number(residual.sigma),
            optional_number(residual.standardised),
            residual.state
        ));
    }
    record
}

// Reads `OPTION value` pairs from words[3..], each option once, as the
// options named.
fn option_values<'w>(
    words: &'w [String],
    verb: &str,
    options: &[&'static str],
) -> Result<Vec<(&'static str, &'w str)>> {
    let mut given: Vec<(&'static str, &'w str)> = Vec::new();
    let mut i = 3;
    while i < words.len() {
        let Some(option) = options.iter().copied().find(|option| same_word(&words[i], option))
        else {
            return Err(refused(format!(
                "'{}' is not an option of SURVEY {verb}",
                words[i]
            )));
        };
        if given.iter().any(|(each, _)| *each == option) {
            return Err(refused(format!("{option} is given twice")));
        }
        let Some(value) = words.get(i + 1) else {
            return Err(refused(format!("{option} needs a value")));
        };
        given.push((option, value.as_str()));
        i += 2;
    }
    Ok(given)
}

fn value_of<'w>(given: &[(&'static str, &'w str)], option: &str) -> Option<&'w str> {
    given
        .iter()
        .find(|(each, _)| *each == option)
        .map(|(_, value)| *value)
}

fn job_word<'w>(words: &'w [String], verb: &str) -> Result<&'w str> {
    words
        .get(2)
        .map(String::as_str)
        .ok_or_else(|| refused(format!("SURVEY {verb} needs a job, as SURVEY JOBS lists them")))
}

fn run_observations(document: &Document, words: &[String]) -> Result<String> {
    let job_id = job_word(words, "OBSERVATIONS")?;
    let given = option_values(words, "OBSERVATIONS", &["SETUP", "TARGET"])?;
    let listing = job_observations(
        document,
        job_id,
        value_of(&given, "SETUP"),
        value_of(&given, "TARGET"),
    )?;
    let mut reply = format!(
        "observations job={} file={} setups={} observations={} excluded={} listed={} method={}",
        record_text(&listing.job_id),
        record_text(&listing.file),
        listing.setups.len(),
        listing.observations,
        listing.excluded,
        listing.rows.len(),
        record_text(&listing.method)
    );
    for row in &listing.rows {
        reply.push_str(&observation_record(row));
    }
    Ok(reply)
}

// ---- SURVEY RESIDUALS --------------------------------------------------------------

/// One face-left / face-right pair the reduction checked: its spreads
/// (horizontal and zenith in radians, distance in metres) and how far past its
/// tolerance the worst of them is (`ratio`, the spread over the tolerance: 1
/// is on it).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FacePairRow {
    pub setup: String,
    pub target: String,
    pub left: usize,
    pub right: usize,
    pub horizontal: Option<f64>,
    pub zenith: Option<f64>,
    pub distance: Option<f64>,
    pub within: bool,
    pub ratio: f64,
}

/// A misclosure the reduction found: a point shot again from another setup
/// ("101 from setup S2", a repeated shot's spread), a second GNSS position,
/// a traverse's closure. Metres and radians.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MisclosureRow {
    pub name: String,
    pub northing: Option<f64>,
    pub easting: Option<f64>,
    pub linear: Option<f64>,
    pub height: Option<f64>,
    pub angular: Option<f64>,
    pub within: Option<bool>,
}

/// One residual of an adjustment or a resection.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ResidualRow {
    /// The adjustment's method, or "resection at <setup>".
    pub of: String,
    /// The adjustment's label of the observation.
    pub observation: String,
    pub record: usize,
    /// v = adjusted - observed: radians when `angular`, metres otherwise.
    pub residual: f64,
    pub angular: bool,
    pub sigma: f64,
    pub redundancy: f64,
    pub standardised: Option<f64>,
    pub state: &'static str,
}

/// A point the reduction gave a precision: one sigma, metres.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PointRow {
    pub id: String,
    pub method: String,
    pub sigma_northing: Option<f64>,
    pub sigma_easting: Option<f64>,
    pub sigma_height: Option<f64>,
}

/// What a job's reduction makes of its observations, as SURVEY RESIDUALS
/// gives it. `kind` says which: "radiation" adjusts nothing, so its face pairs
/// and misclosures (repeated shots) are the measure; "traverse" and "network"
/// add the adjustments' residuals and standardised residuals. Each list worst
/// first; the totals are of the whole report, whatever WORST kept.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ResidualsListing {
    pub job_id: String,
    pub kind: &'static str,
    pub method: String,
    pub adjustments: Vec<AdjustmentReport>,
    pub face_pairs: Vec<FacePairRow>,
    pub face_pairs_total: usize,
    pub outside_tolerance: usize,
    pub misclosures: Vec<MisclosureRow>,
    pub misclosures_total: usize,
    pub residuals: Vec<ResidualRow>,
    pub residuals_total: usize,
    pub flagged: usize,
    pub points: Vec<PointRow>,
    pub points_total: usize,
}

fn kind_of(settings: &ReductionSettings) -> &'static str {
    match settings.method {
        AdjustmentMethod::None => "radiation",
        AdjustmentMethod::Traverse => "traverse",
        AdjustmentMethod::Network => "network",
    }
}

fn worst_first<T>(rows: &mut [T], key: impl Fn(&T) -> f64) {
    // Stable: rows the key cannot tell apart keep the report's order.
    rows.sort_by(|a, b| key(b).partial_cmp(&key(a)).unwrap_or(Ordering::Equal));
}

/// The residual report of a job: the job's stored bytes reduced with its
/// settings, as Preview does, each list worst first and cut to its `worst`
/// rows when given. NotFound for a job the drawing does not have.
pub fn job_residuals(
    document: &Document,
    job_id: &str,
    worst: Option<usize>,
) -> Result<ResidualsListing> {
    let job = job_of(document, job_id)?;
    let run = reduce_job(document, job)?;
    let report = &run.outcome.report;
    let tolerance = &job.settings.face_tolerances;
    let mut listing = ResidualsListing {
        job_id: job.id.clone(),
        kind: kind_of(&job.settings),
        method: method_text(&job.settings),
        adjustments: report.adjustments.clone(),
        ..ResidualsListing::default()
    };

    listing.face_pairs = report
        .face_pairs
        .iter()
        .map(|pair| {
            let over = |spread: Option<f64>, allowed: f64| spread.map_or(0.0, |s| s / allowed);
            FacePairRow {
                setup: pair.station_id.clone(),
                target: pair.target_id.clone(),
                left: pair.left_pointing,
                right: pair.right_pointing,
                horizontal: pair.horizontal_spread,
                zenith: pair.zenith_spread,
                distance: pair.distance_spread,
                within: pair.within_tolerance,
                ratio: over(pair.horizontal_spread, tolerance.horizontal)
                    .max(over(pair.zenith_spread, tolerance.zenith))
                    .max(over(pair.distance_spread, tolerance.distance)),
            }
        })
        .collect();
    listing.face_pairs_total = listing.face_pairs.len();
    listing.outside_tolerance = listing.face_pairs.iter().filter(|pair| !pair.within).count();
    worst_first(&mut listing.face_pairs, |pair| pair.ratio);

    listing.misclosures = report
        .misclosures
        .iter()
        .map(|misclosure| MisclosureRow {
            name: misclosure.name.clone(),
            northing: misclosure.northing,
            easting: misclosure.easting,
            linear: misclosure.linear,
            height: misclosure.height,
            angular: misclosure.angular,
            within: misclosure.within_tolerance,
        })
        .collect();
    listing.misclosures_total = listing.misclosures.len();
    worst_first(&mut listing.misclosures, |row| {
        row.linear
            .or(row.height.map(f64::abs))
            .or(row.angular.map(f64::abs))
            .unwrap_or(0.0)
    });

    let resections = report.resections.iter().flat_map(|resection| {
        let of = format!("resection at {}", resection.station_id);
        std::iter::once((of.clone(), &resection.horizontal))
            .chain(resection.height.iter().map(move |height| (of.clone(), height)))
    });
    let adjustments = report
        .adjustments
        .iter()
        .map(|adjustment| (adjustment.method.clone(), adjustment))
        .chain(resections);
    for (of, adjustment) in adjustments {
        for residual in &adjustment.residuals {
            listing.residuals.push(ResidualRow {
                of: of.clone(),
                observation: residual.observation.clone(),
                record: residual.source.record_number,
                residual: residual.residual,
                angular: residual.angular,
                sigma: residual.sigma,
                redundancy: residual.redundancy_number,
                standardised: residual.standardised,
                state: residual_state(residual.flagged, residual.rejected),
            });
        }
    }
    listing.residuals_total = listing.residuals.len();
    listing.flagged = listing
        .residuals
        .iter()
        .filter(|row| row.state != "used")
        .count();
    worst_first(&mut listing.residuals, |row| match row.standardised {
        Some(standardised) => standardised.abs(),
        None if row.sigma > 0.0 => row.residual.abs() / row.sigma,
        None => row.residual.abs(),
    });

    listing.points = report
        .coordinates
        .iter()
        .filter(|point| {
            point.sigma_northing.is_some()
                || point.sigma_easting.is_some()
                || point.sigma_elevation.is_some()
        })
        .map(|point| PointRow {
            id: point.point_id.clone(),
            method: String::from(katana_survey::data_model::to_string(point.method)),
            sigma_northing: point.sigma_northing,
            sigma_easting: point.sigma_easting,
            sigma_height: point.sigma_elevation,
        })
        .collect();
    listing.points_total = listing.points.len();
    worst_first(&mut listing.points, |point| {
        point
            .sigma_northing
            .unwrap_or(0.0)
            .max(point.sigma_easting.unwrap_or(0.0))
            .max(point.sigma_height.unwrap_or(0.0))
    });

    if let Some(worst) = worst {
        listing.face_pairs.truncate(worst);
        listing.misclosures.truncate(worst);
        listing.residuals.truncate(worst);
        listing.points.truncate(worst);
    }
    Ok(listing)
}

fn yes_no(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}

fn run_residuals(document: &Document, words: &[String]) -> Result<String> {
    let job_id = job_word(words, "RESIDUALS")?;
    let given = option_values(words, "RESIDUALS", &["WORST"])?;
    let worst = match value_of(&given, "WORST") {
        None => None,
        Some(text) => match text.parse::<usize>() {
            Ok(count) if count > 0 && text.bytes().all(|byte| byte.is_ascii_digit()) => {
                Some(count)
            }
            _ => {
                return Err(refused(format!(
                    "WORST takes a whole number of 1 or more, and '{text}' is not one"
                )));
            }
        },
    };
    let listing = job_residuals(document, job_id, worst)?;
    let mut reply = format!(
        "residuals job={} kind={} method={} face_pairs={} outside_tolerance={} misclosures={} \
         residuals={} flagged={} points={} worst={}",
        record_text(&listing.job_id),
        listing.kind,
        record_text(&listing.method),
        listing.face_pairs_total,
        listing.outside_tolerance,
        listing.misclosures_total,
        listing.residuals_total,
        listing.flagged,
        listing.points_total,
        worst.map_or_else(|| String::from("all"), |count| format!("{count}"))
    );
    for adjustment in &listing.adjustments {
        reply.push_str(&adjustment_record(adjustment));
    }
    for pair in &listing.face_pairs {
        reply.push_str(&format!(
            "\nface_pair setup={} target={} left={} right={} horizontal={} zenith={} \
             distance={} within={}",
            record_text(&pair.setup),
            record_text(&pair.target),
            pair.left,
            pair.right,
            optional_number(pair.horizontal),
            optional_number(pair.zenith),
            optional_number(pair.distance),
            yes_no(pair.within)
        ));
    }
    for row in &listing.misclosures {
        reply.push_str(&format!(
            "\nmisclosure name={} northing={} easting={} linear={} height={} angular={} within={}",
            record_text(&row.name),
            optional_number(row.northing),
            optional_number(row.easting),
            optional_number(row.linear),
            optional_number(row.height),
            optional_number(row.angular),
            row.within.map_or("none", yes_no)
        ));
    }
    for row in &listing.residuals {
        reply.push_str(&format!(
            "\nresidual of={} observation={} record={} residual={} unit={} sigma={} \
             redundancy={} standardised={} state={}",
            record_text(&row.of),
            record_text(&row.observation),
            row.record,
            record_number(row.residual),
            if row.angular { "rad" } else { "m" },
            record_number(row.sigma),
            record_number(row.redundancy),
            optional_number(row.standardised),
            row.state
        ));
    }
    for point in &listing.points {
        reply.push_str(&format!(
            "\npoint id={} method={} sigma_northing={} sigma_easting={} sigma_height={}",
            record_text(&point.id),
            record_text(&point.method),
            optional_number(point.sigma_northing),
            optional_number(point.sigma_easting),
            optional_number(point.sigma_height)
        ));
    }
    Ok(reply)
}

// ---- re-adjusting: EXCLUDE, INCLUDE, READJUST --------------------------------------

/// What a re-adjusting line does with the job's points the person has changed
/// by hand since the job placed them. Keep is the default, as it is the
/// dialog's and cad's: the person's edit stands, and the reply and the report
/// name it. Refuse changes nothing at all when there is any such point, and
/// names them: for an agent that must not re-adjust over a person's work
/// unasked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HandEdits {
    #[default]
    Keep,
    Overwrite,
    Refuse,
}

impl HandEdits {
    pub fn word(self) -> &'static str {
        match self {
            Self::Keep => "keep",
            Self::Overwrite => "overwrite",
            Self::Refuse => "refuse",
        }
    }

    fn named(word: &str) -> Result<Self> {
        [Self::Keep, Self::Overwrite, Self::Refuse]
            .into_iter()
            .find(|each| same_word(word, each.word()))
            .ok_or_else(|| {
                refused(format!(
                    "HANDEDITS takes keep, overwrite or refuse, and '{word}' is none of them"
                ))
            })
    }
}

struct Readjusted {
    changes: SurveyJobChanges,
    report: Option<ReductionReport>,
}

// Re-adjusts the job with `settings`: cad's ReadjustSurveyJobCommand, ONE undo
// step, run at once. `read` is the job's stored bytes already read, handed to
// the command so they are not read twice.
fn readjust(
    document: &mut Document,
    job_id: &str,
    settings: ReductionSettings,
    hand_edits: HandEdits,
    read: ReadResult,
) -> Result<Readjusted> {
    let job = job_of(document, job_id)?;
    if hand_edits == HandEdits::Refuse {
        let edits = hand_edits_of(document.model(), job);
        if !edits.is_empty() {
            let mut which = Vec::new();
            if !edits.edited.is_empty() {
                which.push(format!("moved or re-levelled: {}", edits.edited.join(", ")));
            }
            if !edits.deleted.is_empty() {
                which.push(format!("deleted: {}", edits.deleted.join(", ")));
            }
            return Err(Error::new(
                ErrorCode::InvalidState,
                format!(
                    "survey job {job_id} has points changed by hand since it placed them ({}), \
                     and HANDEDITS refuse re-adjusts only a job with none; nothing was \
                     changed. Say HANDEDITS keep to leave them where they stand, or HANDEDITS \
                     overwrite to put them where the new run computes them",
                    which.join("; ")
                ),
            ));
        }
    }
    let mut context = reduction_context_for(document)?;
    context.input = report_input_for(&read, &job.source_file_name);
    context.created_utc = now_utc();
    let own = job.id.clone();
    let request = SurveyJobReadjustment {
        job_id: job.id.clone(),
        settings,
        context,
        hand_edits: if hand_edits == HandEdits::Overwrite {
            HandEditPolicy::Overwrite
        } else {
            HandEditPolicy::Keep
        },
        parser_version: read.parser_version.clone(),
        // HOW a job imported coded or strung is finished again: as an import
        // into this drawing is, which is what the dialog's Apply passes too.
        finish: survey_import_finish(document, None, None).options,
    };
    let project = read.project;
    let stored = stored_job_reader();
    let reader: SurveyJobReader = Box::new(move |job: &SurveyJob| -> Result<SurveyProject> {
        if job.id == own {
            return Ok(project.clone());
        }
        stored(job)
    });
    let command =
        ReadjustSurveyJobCommand::new(document, request, Some(reader), Some(default_reduction()));
    let results = command.results();
    document.execute(Box::new(command))?;
    Ok(Readjusted {
        changes: results.changes(),
        report: results.report(),
    })
}

fn readjusted_head(job_id: &str, excluded: usize, done: &Readjusted, hand_edits: HandEdits) -> String {
    let changes = &done.changes;
    format!(
        "readjusted job={} excluded={excluded} moved={} created={} removed={} \
         edited_by_hand={} deleted_by_hand={} not_drawn={} hand_edits={}",
        record_text(job_id),
        changes.moved.len(),
        changes.created.len(),
        changes.removed.len(),
        changes.edited_by_hand.len(),
        changes.deleted_by_hand.len(),
        changes.not_drawn.len(),
        hand_edits.word()
    )
}

// Each point the re-adjustment touched or found touched, then the reduction's
// records and its warnings, as SURVEY IMPORT gives them.
fn readjusted_tail(done: &Readjusted) -> String {
    let changes = &done.changes;
    let mut tail = String::new();
    let mut named = 0_usize;
    let mut total = 0_usize;
    for (change, ids) in [
        ("moved", &changes.moved),
        ("created", &changes.created),
        ("removed", &changes.removed),
        ("edited_by_hand", &changes.edited_by_hand),
        ("deleted_by_hand", &changes.deleted_by_hand),
        ("not_drawn", &changes.not_drawn),
    ] {
        for id in ids {
            total += 1;
            if named < LISTED_POINTS {
                named += 1;
                tail.push_str(&format!("\npoint id={} change={change}", record_text(id)));
            }
        }
    }
    if total > named {
        tail.push_str(&format!("\npoints_more={}", total - named));
    }
    if let Some(report) = &done.report {
        tail.push_str(&reduction_records(report));
        for warning in report.warnings.iter().take(LISTED_WARNINGS) {
            tail.push_str(&format!(
                "\nreduction_warning text={}",
                record_text(&warning.text)
            ));
        }
        if report.warnings.len() > LISTED_WARNINGS {
            tail.push_str(&format!(
                "\nreduction_warnings_more={}",
                report.warnings.len() - LISTED_WARNINGS
            ));
        }
    }
    tail
}

fn run_exclusion(document: &mut Document, words: &[String], exclude: bool) -> Result<String> {
    let verb = if exclude { "EXCLUDE" } else { "INCLUDE" };
    let job_id = job_word(words, verb)?;
    let mut ids: Vec<ObservationId> = Vec::new();
    let mut hand_edits: Option<HandEdits> = None;
    let mut i = 3;
    while i < words.len() {
        if same_word(&words[i], HANDEDITS) {
            if hand_edits.is_some() {
                return Err(refused(String::from("HANDEDITS is given twice")));
            }
            let Some(value) = words.get(i + 1) else {
                return Err(refused(String::from("HANDEDITS needs a value")));
            };
            hand_edits = Some(HandEdits::named(value)?);
            i += 2;
            continue;
        }
        let Some(id) = ObservationId::parse(&words[i]) else {
            return Err(not_an_id(&words[i]));
        };
        if ids.contains(&id) {
            return Err(refused(format!("observation {id} is named twice")));
        }
        ids.push(id);
        i += 1;
    }
    if ids.is_empty() {
        return Err(refused(format!(
            "SURVEY {verb} needs at least one observation id after the job"
        )));
    }
    let hand_edits = hand_edits.unwrap_or_default();

    let (before, read) = {
        let job = job_of(document, job_id)?;
        (job.settings.clone(), read_stored_job(job)?)
    };
    let missing: Vec<String> = ids
        .iter()
        .filter(|id| find_observation(&read.project, **id).is_none())
        .map(|id| format!("{id}"))
        .collect();
    if !missing.is_empty() {
        return Err(Error::new(
            ErrorCode::NotFound,
            format!(
                "survey job {job_id} has no observation {}; SURVEY OBSERVATIONS {job_id} lists \
                 its {} observation(s) by id",
                listed(&missing),
                named_observations(&read.project).len()
            ),
        ));
    }
    let mut excluded = before.excluded_observations.clone();
    let mut changed = Vec::new();
    let mut unchanged = Vec::new();
    for id in ids {
        if excluded.contains(&id) == exclude {
            unchanged.push(id);
        } else {
            changed.push(id);
            if exclude {
                excluded.push(id);
            } else {
                excluded.retain(|each| *each != id);
            }
        }
    }
    let unchanged_text: Vec<String> = unchanged.iter().map(|id| format!("{id}")).collect();
    if changed.is_empty() {
        // Nothing to do is said, and is no failure: no re-adjustment runs, so
        // no undo step is made of nothing.
        return Ok(format!(
            "unchanged job={} excluded={} ids={} reason={}",
            record_text(job_id),
            excluded.len(),
            unchanged_text.join(","),
            if exclude {
                "already-excluded"
            } else {
                "not-excluded"
            }
        ));
    }
    excluded.sort_unstable();
    let count = excluded.len();
    let settings = ReductionSettings {
        excluded_observations: excluded,
        ..before
    };
    let records = observation_records(
        &read.project,
        &changed,
        if exclude { "excluded" } else { "included" },
    );
    let done = readjust(document, job_id, settings, hand_edits, read)?;
    let mut reply = readjusted_head(job_id, count, &done, hand_edits);
    reply.push_str(&records);
    if !unchanged.is_empty() {
        reply.push_str(&format!("\nunchanged ids={}", unchanged_text.join(",")));
    }
    reply.push_str(&readjusted_tail(&done));
    Ok(reply)
}

// The key of a settings line; the whole line when it has no '='.
fn key_of(line: &str) -> &str {
    line.split_once('=').map_or(line, |(key, _)| key)
}

// Each line of the settings' text that the re-adjustment changed, as a
// `setting` record, so the reply says what it ran with: a line new or
// changed with its value, a key gone (observations.exclude cleared) with
// none.
fn changed_settings(before: &ReductionSettings, after: &ReductionSettings) -> String {
    let old = serialise_reduction_settings(before);
    let new = serialise_reduction_settings(after);
    let old_lines: BTreeSet<&str> = old.lines().collect();
    let new_keys: BTreeSet<&str> = new.lines().map(key_of).collect();
    let mut records = String::new();
    for line in new.lines().filter(|line| !old_lines.contains(line)) {
        let (key, value) = line.split_once('=').unwrap_or((line, ""));
        records.push_str(&format!(
            "\nsetting key={} value={}",
            record_text(key),
            record_text(value)
        ));
    }
    let mut gone = BTreeSet::new();
    for line in old.lines() {
        let key = key_of(line);
        if !new_keys.contains(key) && gone.insert(key) {
            records.push_str(&format!("\nsetting key={} value=", record_text(key)));
        }
    }
    records
}

fn run_readjust(document: &mut Document, words: &[String]) -> Result<String> {
    let job_id = job_word(words, "READJUST")?;
    let mut items: Vec<String> = Vec::new();
    let mut set_given = false;
    let mut hand_edits: Option<HandEdits> = None;
    let mut i = 3;
    while i < words.len() {
        if same_word(&words[i], HANDEDITS) {
            if hand_edits.is_some() {
                return Err(refused(String::from("HANDEDITS is given twice")));
            }
            let Some(value) = words.get(i + 1) else {
                return Err(refused(String::from("HANDEDITS needs a value")));
            };
            hand_edits = Some(HandEdits::named(value)?);
            i += 2;
        } else if same_word(&words[i], "SET") {
            if set_given {
                return Err(refused(String::from("SET is given twice")));
            }
            set_given = true;
            i += 1;
            while i < words.len() && !same_word(&words[i], HANDEDITS) && !same_word(&words[i], "SET")
            {
                items.push(words[i].clone());
                i += 1;
            }
            if items.is_empty() {
                return Err(refused(String::from(
                    "SET needs at least one <key>=<value>",
                )));
            }
        } else {
            return Err(refused(format!(
                "'{}' is not an option of SURVEY READJUST",
                words[i]
            )));
        }
    }
    let hand_edits = hand_edits.unwrap_or_default();
    let (before, read) = {
        let job = job_of(document, job_id)?;
        (job.settings.clone(), read_stored_job(job)?)
    };
    let settings = settings_with_items(&before, &items)?;
    check_excluded_ids(&read.project, &settings)?;
    let changed = changed_settings(&before, &settings);
    let count = settings.excluded_observations.len();
    let done = readjust(document, job_id, settings, hand_edits, read)?;
    let mut reply = readjusted_head(job_id, count, &done, hand_edits);
    reply.push_str(&changed);
    reply.push_str(&readjusted_tail(&done));
    Ok(reply)
}

// ---- the dispatch ------------------------------------------------------------------

/// Runs a SURVEY line whose second word is one of the job verbs above; None
/// for any other, which is SURVEY READ's, IMPORT's or EXPORT's. InvalidArgument
/// for a line the grammar does not take; NotFound for a job, a setup or an
/// observation the drawing does not have; InvalidState for HANDEDITS refuse
/// over a job with points changed by hand; the reader's, the reduction's or
/// the re-adjustment's own error otherwise - each with the drawing unchanged.
pub fn run_survey_job_line(document: &mut Document, words: &[String]) -> Option<Result<String>> {
    let verb = words.get(1)?.to_ascii_uppercase();
    Some(match verb.as_str() {
        "JOBS" => run_jobs(document, words),
        "OBSERVATIONS" => run_observations(document, words),
        "EXCLUDE" => run_exclusion(document, words, true),
        "INCLUDE" => run_exclusion(document, words, false),
        "READJUST" => run_readjust(document, words),
        "RESIDUALS" => run_residuals(document, words),
        _ => return None,
    })
}
